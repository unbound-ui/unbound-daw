use crate::views::spatial_object_panner_ui::state::{
    BinauralDistanceMode, ObjectPannerViewMode, UnifiedBedLayout,
};

pub const COPY_ACC_ROOT: &str = "空间对象球面声像控制面板";
pub const COPY_ACC_CANVAS: &str = "空间对象球面声像定位与双耳监听交互画布";
pub const COPY_VIEW_TITLE: &str = "空间对象球面声像仪";
pub const COPY_VIEW_SUBTITLE: &str = "统一床声道与动态对象球面定位";

pub const COPY_VIEW_TOP: &str = "俯视";
pub const COPY_VIEW_FRONT: &str = "正视";
pub const COPY_VIEW_SIDE: &str = "侧视";

pub const COPY_LAYOUT_20: &str = "2.0 立体声";
pub const COPY_LAYOUT_51: &str = "5.1 环绕声";
pub const COPY_LAYOUT_712: &str = "7.1.2 全景声";
pub const COPY_LAYOUT_714: &str = "7.1.4 全景声";
pub const COPY_LAYOUT_914: &str = "9.1.4 全景声";
pub const COPY_LAYOUT_916: &str = "9.1.6 全景声";

pub const COPY_BINAURAL_OFF: &str = "关闭";
pub const COPY_BINAURAL_NEAR: &str = "近场";
pub const COPY_BINAURAL_MID: &str = "中场";
pub const COPY_BINAURAL_FAR: &str = "远场";

pub const COPY_CARDINAL_FRONT: &str = "前";
pub const COPY_CARDINAL_BACK: &str = "后";
pub const COPY_CARDINAL_LEFT: &str = "左";
pub const COPY_CARDINAL_RIGHT: &str = "右";
pub const COPY_CARDINAL_TOP: &str = "顶";
pub const COPY_CARDINAL_FLOOR: &str = "底";

pub const COPY_MONITOR_HEADING: &str = "双耳监听与交叉馈电互锁";
pub const COPY_MONITOR_ON: &str = "双耳渲染已开启";
pub const COPY_MONITOR_OFF: &str = "双耳渲染已关闭";
pub const COPY_INTERLOCK_BYPASSED: &str = "交叉馈电已自动旁路";
pub const COPY_INTERLOCK_NORMAL: &str = "交叉馈电跟随控制室";

pub const COPY_OBJECT_HEADING: &str = "当前选中对象";
pub const COPY_NO_SELECTION: &str = "未选中动态对象";
pub const COPY_LABEL_POSITION: &str = "归一化坐标";
pub const COPY_LABEL_SPHERICAL: &str = "球面坐标";
pub const COPY_LABEL_SPREAD: &str = "空间扩散";
pub const COPY_LABEL_GAIN: &str = "线性增益";
pub const COPY_LABEL_DISTANCE_MODE: &str = "双耳距离档位";
pub const COPY_BTN_MUTE: &str = "静音";
pub const COPY_BTN_UNMUTE: &str = "发声";
pub const COPY_LISTENER_LABEL: &str = "听音位";

pub const COPY_TELEMETRY_HEADING: &str = "实时预算与声场遥测";
pub const COPY_TELEMETRY_SAFE: &str = "实时预算安全";
pub const COPY_TELEMETRY_WARN: &str = "接近预算阈值，准备降阶";
pub const COPY_TELEMETRY_OVER: &str = "超出预算，已触发降阶";
pub const COPY_TELEMETRY_XRUN_OK: &str = "零欠载";
pub const COPY_METER_HEADING: &str = "扬声器通道电平";

pub const COPY_ERR_CHANNEL_BUDGET: &str = "全景声床声道与动态对象总数超出 128 通道上限";
pub const COPY_ERR_NON_FINITE: &str = "空间坐标包含非法数值（非数或无穷大）";
pub const COPY_ERR_OBJECT_MISSING: &str = "未找到指定的动态对象";
pub const COPY_ERR_INVALID_GAIN: &str = "对象增益或扩散参数超出有效范围";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_VIEW_TOP,
    COPY_VIEW_FRONT,
    COPY_VIEW_SIDE,
    COPY_LAYOUT_20,
    COPY_LAYOUT_51,
    COPY_LAYOUT_712,
    COPY_LAYOUT_714,
    COPY_LAYOUT_914,
    COPY_LAYOUT_916,
    COPY_BINAURAL_OFF,
    COPY_BINAURAL_NEAR,
    COPY_BINAURAL_MID,
    COPY_BINAURAL_FAR,
    COPY_CARDINAL_FRONT,
    COPY_CARDINAL_BACK,
    COPY_CARDINAL_LEFT,
    COPY_CARDINAL_RIGHT,
    COPY_CARDINAL_TOP,
    COPY_CARDINAL_FLOOR,
    COPY_MONITOR_HEADING,
    COPY_MONITOR_ON,
    COPY_MONITOR_OFF,
    COPY_INTERLOCK_BYPASSED,
    COPY_INTERLOCK_NORMAL,
    COPY_OBJECT_HEADING,
    COPY_NO_SELECTION,
    COPY_LABEL_POSITION,
    COPY_LABEL_SPHERICAL,
    COPY_LABEL_SPREAD,
    COPY_LABEL_GAIN,
    COPY_LABEL_DISTANCE_MODE,
    COPY_BTN_MUTE,
    COPY_BTN_UNMUTE,
    COPY_LISTENER_LABEL,
    COPY_TELEMETRY_HEADING,
    COPY_TELEMETRY_SAFE,
    COPY_TELEMETRY_WARN,
    COPY_TELEMETRY_OVER,
    COPY_TELEMETRY_XRUN_OK,
    COPY_METER_HEADING,
    COPY_ERR_CHANNEL_BUDGET,
    COPY_ERR_NON_FINITE,
    COPY_ERR_OBJECT_MISSING,
    COPY_ERR_INVALID_GAIN,
];

#[must_use]
pub const fn view_mode_label(mode: ObjectPannerViewMode) -> &'static str {
    match mode {
        ObjectPannerViewMode::TopDown => COPY_VIEW_TOP,
        ObjectPannerViewMode::Front => COPY_VIEW_FRONT,
        ObjectPannerViewMode::Side => COPY_VIEW_SIDE,
    }
}

#[must_use]
pub const fn bed_layout_label(layout: UnifiedBedLayout) -> &'static str {
    match layout {
        UnifiedBedLayout::Stereo20 => COPY_LAYOUT_20,
        UnifiedBedLayout::Surround51 => COPY_LAYOUT_51,
        UnifiedBedLayout::Atmos712 => COPY_LAYOUT_712,
        UnifiedBedLayout::Atmos714 => COPY_LAYOUT_714,
        UnifiedBedLayout::Atmos914 => COPY_LAYOUT_914,
        UnifiedBedLayout::Atmos916 => COPY_LAYOUT_916,
    }
}

#[must_use]
pub const fn binaural_mode_label(mode: BinauralDistanceMode) -> &'static str {
    match mode {
        BinauralDistanceMode::Off => COPY_BINAURAL_OFF,
        BinauralDistanceMode::Near => COPY_BINAURAL_NEAR,
        BinauralDistanceMode::Mid => COPY_BINAURAL_MID,
        BinauralDistanceMode::Far => COPY_BINAURAL_FAR,
    }
}

#[must_use]
pub fn format_channel_budget(bed_count: usize, object_count: usize, max_total: usize) -> String {
    let used = bed_count.saturating_add(object_count);
    format!("通道 {used}/{max_total}（床 {bed_count} + 对象 {object_count}）")
}

#[must_use]
pub fn format_cartesian_readout(x: f64, y: f64, z: f64) -> String {
    format!("左右 {x:+.2}  前后 {y:+.2}  高度 {z:.2}")
}

#[must_use]
pub fn format_spherical_readout(azimuth_deg: f64, elevation_deg: f64, radius: f64) -> String {
    format!("方位 {azimuth_deg:+.1}°  仰角 {elevation_deg:+.1}°  半径 {radius:.2}")
}

#[must_use]
pub fn format_spread_percent(spread: f64) -> String {
    let val = if spread.is_finite() {
        (spread.clamp(0.0, 1.0) * 100.0).round() as u32
    } else {
        0
    };
    format!("扩散 {val}%")
}

#[must_use]
pub fn format_gain_linear(gain: f64) -> String {
    let val = if gain.is_finite() {
        gain.clamp(0.0, 2.0)
    } else {
        0.0
    };
    format!("增益 {val:.2} 倍")
}

#[must_use]
pub fn format_budget_readout(rt_micros: u32, budget_micros: u32) -> String {
    format!("耗时 {rt_micros} 微秒 / 预算 {budget_micros} 微秒")
}

#[must_use]
pub fn format_xrun_readout(xrun_count: u64) -> String {
    if xrun_count == 0 {
        COPY_TELEMETRY_XRUN_OK.to_string()
    } else {
        format!("欠载 {xrun_count} 次")
    }
}

#[must_use]
pub fn format_energy_readout(hoa_energy: f64, speaker_energy: f64) -> String {
    let hoa = if hoa_energy.is_finite() {
        hoa_energy.max(0.0)
    } else {
        0.0
    };
    let spk = if speaker_energy.is_finite() {
        speaker_energy.max(0.0)
    } else {
        0.0
    };
    format!("高阶能量 {hoa:.3}  扬声器能量 {spk:.3}")
}

#[must_use]
pub fn format_object_badge(object_id: u32, muted: bool) -> String {
    if muted {
        format!("对象 {object_id}（静音）")
    } else {
        format!("对象 {object_id}")
    }
}
