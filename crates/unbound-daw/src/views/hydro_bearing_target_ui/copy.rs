pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "水声方位历程与多普勒航迹"),
    ("section_bearing", "波束方位能量扇区"),
    ("section_targets", "目标航迹解算清单"),
    ("motion_closing", "正在接近"),
    ("motion_opening", "正在远离"),
    ("motion_stationary", "相对静止"),
    ("badge_detected", "已捕获"),
    ("badge_weak", "弱信号"),
    ("action_export_csv", "导出航迹报表"),
    ("empty_targets", "当前海区未检出被动声呐目标"),
];

pub const COPY_MISSION_PREFIX: &str = "监测任务";
pub const COPY_EMPTY_SECTORS: &str = "暂无波束方位能量采样数据";
pub const COPY_COL_ID: &str = "编号";
pub const COPY_COL_NAME: &str = "目标名称";
pub const COPY_COL_BEARING: &str = "方位角";
pub const COPY_COL_RANGE: &str = "距离";
pub const COPY_COL_EXCESS: &str = "声呐余量";
pub const COPY_COL_VELOCITY: &str = "径向航速";
pub const COPY_COL_MOTION: &str = "运动态势";
pub const COPY_COL_STATUS: &str = "状态";
pub const COPY_MARGIN_SUMMARY: &str = "平均检测余量";
pub const COPY_PEAK_MARGIN: &str = "峰值余量";
pub const COPY_DETECTED_COUNT: &str = "已捕获目标";
pub const COPY_WEAK_COUNT: &str = "弱信号目标";
pub const COPY_SECTOR_COUNT: &str = "有效扇区";
pub const COPY_EXPORT_READY: &str = "报表就绪";
pub const COPY_DB_UNIT: &str = "分贝";
pub const COPY_DEG_UNIT: &str = "度";
pub const COPY_M_UNIT: &str = "米";
pub const COPY_MPS_UNIT: &str = "米每秒";

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
