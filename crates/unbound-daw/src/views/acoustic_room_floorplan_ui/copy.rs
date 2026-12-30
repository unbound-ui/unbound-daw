pub const COPY_PANEL_TITLE: &str = "声学房间平面与衰减谱";
pub const COPY_SUBTITLE_FLOORPLAN: &str = "二维声学房间平面图与早期反射射线";
pub const COPY_SUBTITLE_SPECTRUM: &str = "三维透视时间频率衰减谱";
pub const COPY_SUBTITLE_TELEMETRY: &str = "早期与晚期能量遥测";

pub const COPY_MODE_FLOORPLAN: &str = "平面与射线";
pub const COPY_MODE_SPECTRUM: &str = "三维衰减谱";
pub const COPY_MODE_DUAL: &str = "双视图";

pub const COPY_SOURCE_LABEL: &str = "声源";
pub const COPY_LISTENER_LABEL: &str = "听者";
pub const COPY_YAW_LABEL: &str = "朝向";
pub const COPY_DIRECT_LEGEND: &str = "直达声";
pub const COPY_FIRST_ORDER_LEGEND: &str = "一阶反射";
pub const COPY_HIGHER_ORDER_LEGEND: &str = "高阶反射";

pub const COPY_WALL_FRONT: &str = "前墙";
pub const COPY_WALL_BACK: &str = "后墙";
pub const COPY_WALL_LEFT: &str = "左墙";
pub const COPY_WALL_RIGHT: &str = "右墙";
pub const COPY_WALL_CEILING: &str = "顶棚";
pub const COPY_WALL_FLOOR: &str = "地面";

pub const COPY_MATERIAL_ACOUSTIC_FOAM: &str = "吸声棉";
pub const COPY_MATERIAL_HEAVY_VELVET: &str = "厚绒幕布";
pub const COPY_MATERIAL_WOOD_PANELING: &str = "木质护墙板";
pub const COPY_MATERIAL_PLASTER_WALL: &str = "石膏粉刷墙";
pub const COPY_MATERIAL_PAINTED_CONCRETE: &str = "涂装混凝土";
pub const COPY_MATERIAL_GLASS_WINDOW: &str = "落地玻璃";
pub const COPY_MATERIAL_MARBLE_STONE: &str = "大理石材";
pub const COPY_MATERIAL_CARPET_FLOOR: &str = "吸声地毯";

pub const COPY_TELEMETRY_EARLY: &str = "早期反射能量";
pub const COPY_TELEMETRY_LATE: &str = "晚期尾音能量";
pub const COPY_TELEMETRY_RT60: &str = "中频混响时间";
pub const COPY_TELEMETRY_RAYS: &str = "反射射线数";

pub const COPY_AXIS_FREQ: &str = "频率轴";
pub const COPY_AXIS_TIME: &str = "衰减时间";
pub const COPY_AXIS_LEVEL: &str = "衰减电平";

pub const COPY_FREQ_TICKS: [&str; 5] = ["63赫兹", "250赫兹", "1千赫", "4千赫", "16千赫"];
pub const COPY_LEVEL_TICKS: [&str; 4] = ["0分贝", "-20分贝", "-40分贝", "-60分贝"];
pub const COPY_TIME_START: &str = "0毫秒";
pub const COPY_TIME_MID: &str = "750毫秒";
pub const COPY_TIME_END: &str = "1.5秒";

pub const COPY_STATUS_HINT_IDLE: &str =
    "拖动声源或听者可实时更新早期反射路径，拖动朝向点旋转听者角度，点击墙面切换吸声材质";
pub const COPY_STATUS_DRAG_SOURCE: &str = "正在移动声源位置（自动保持墙体安全边距）";
pub const COPY_STATUS_DRAG_LISTENER: &str = "正在移动听者位置（自动保持墙体安全边距）";
pub const COPY_STATUS_DRAG_YAW: &str = "正在旋转听者朝向角度";

pub const COPY_ACC_ROOT: &str = "声学房间平面图与三维衰减频谱工作台";
pub const COPY_ACC_CANVAS: &str = "交互式二维声学房间平面与三维衰减频谱画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_SUBTITLE_FLOORPLAN,
    COPY_SUBTITLE_SPECTRUM,
    COPY_SUBTITLE_TELEMETRY,
    COPY_MODE_FLOORPLAN,
    COPY_MODE_SPECTRUM,
    COPY_MODE_DUAL,
    COPY_SOURCE_LABEL,
    COPY_LISTENER_LABEL,
    COPY_YAW_LABEL,
    COPY_DIRECT_LEGEND,
    COPY_FIRST_ORDER_LEGEND,
    COPY_HIGHER_ORDER_LEGEND,
    COPY_WALL_FRONT,
    COPY_WALL_BACK,
    COPY_WALL_LEFT,
    COPY_WALL_RIGHT,
    COPY_WALL_CEILING,
    COPY_WALL_FLOOR,
    COPY_MATERIAL_ACOUSTIC_FOAM,
    COPY_MATERIAL_HEAVY_VELVET,
    COPY_MATERIAL_WOOD_PANELING,
    COPY_MATERIAL_PLASTER_WALL,
    COPY_MATERIAL_PAINTED_CONCRETE,
    COPY_MATERIAL_GLASS_WINDOW,
    COPY_MATERIAL_MARBLE_STONE,
    COPY_MATERIAL_CARPET_FLOOR,
    COPY_TELEMETRY_EARLY,
    COPY_TELEMETRY_LATE,
    COPY_TELEMETRY_RT60,
    COPY_TELEMETRY_RAYS,
    COPY_AXIS_FREQ,
    COPY_AXIS_TIME,
    COPY_AXIS_LEVEL,
    COPY_FREQ_TICKS[0],
    COPY_FREQ_TICKS[1],
    COPY_FREQ_TICKS[2],
    COPY_FREQ_TICKS[3],
    COPY_FREQ_TICKS[4],
    COPY_LEVEL_TICKS[0],
    COPY_LEVEL_TICKS[1],
    COPY_LEVEL_TICKS[2],
    COPY_LEVEL_TICKS[3],
    COPY_TIME_START,
    COPY_TIME_MID,
    COPY_TIME_END,
    COPY_STATUS_HINT_IDLE,
    COPY_STATUS_DRAG_SOURCE,
    COPY_STATUS_DRAG_LISTENER,
    COPY_STATUS_DRAG_YAW,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub fn format_room_dimensions(length_m: f64, width_m: f64, height_m: f64) -> String {
    let volume = (length_m * width_m * height_m).max(0.0);
    format!("长 {length_m:.1}米 · 宽 {width_m:.1}米 · 高 {height_m:.1}米 · 体积 {volume:.0}立方米")
}

#[must_use]
pub fn format_meter_tick(meters: f64) -> String {
    format!("{meters:.1}米")
}

#[must_use]
pub fn format_db_readout(db: f32) -> String {
    if db.is_finite() {
        format!("{db:.1}分贝")
    } else {
        "-60.0分贝".to_string()
    }
}

#[must_use]
pub fn format_rt60_readout(rt60_s: f32) -> String {
    if rt60_s.is_finite() {
        format!("{rt60_s:.2}秒")
    } else {
        "0.00秒".to_string()
    }
}

#[must_use]
pub fn format_ray_summary(ray_count: usize, yaw_deg: f64) -> String {
    let normalized = ((yaw_deg % 360.0) + 360.0) % 360.0;
    format!("射线 {ray_count} 条 · 听者朝向 {normalized:.0}度")
}

#[must_use]
pub fn format_spectrum_summary(slices: usize, bands: usize) -> String {
    format!("{slices} 层时间切片 · {bands} 频段")
}

#[must_use]
pub fn format_wall_badge(wall_name: &str, material_name: &str) -> String {
    format!("{wall_name}：{material_name}")
}

#[must_use]
pub fn format_wall_status(wall_name: &str, material_name: &str, avg_absorption: f64) -> String {
    let pct = (avg_absorption.clamp(0.0, 1.0) * 100.0).round();
    format!("已切换{wall_name}吸声材质为「{material_name}」（平均吸声系数 {pct:.0}%）")
}
