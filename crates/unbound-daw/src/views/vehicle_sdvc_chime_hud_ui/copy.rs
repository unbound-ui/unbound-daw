pub struct VehicleSdvcChimeHudCopy {
    pub panel_title: &'static str,
    pub speed_slider_label: &'static str,
    pub road_surface_label: &'static str,
    pub sdvc_curve_title: &'static str,
    pub adas_radar_title: &'static str,
    pub music_duck_meter_label: &'static str,
    pub trigger_test_chime_action: &'static str,
}

pub const UI_COPY_CATALOG: VehicleSdvcChimeHudCopy = VehicleSdvcChimeHudCopy {
    panel_title: "车速路噪补偿与 ADAS 警示音监控台",
    speed_slider_label: "模拟车速（km/h）",
    road_surface_label: "路面声学工况",
    sdvc_curve_title: "SDVC 三频段路噪动态补偿曲线",
    adas_radar_title: "ADAS 警示音八方位定向路由盘",
    music_duck_meter_label: "媒体闪避衰减量",
    trigger_test_chime_action: "触发定向警示音试听",
};

pub const COPY_BAND_LOW: &str = "低频路噪";
pub const COPY_BAND_MID: &str = "中频胎噪";
pub const COPY_BAND_HIGH: &str = "高频风噪";
pub const COPY_CABIN_NOISE_LABEL: &str = "预估座舱底噪";
pub const COPY_ACTIVE_QUEUE_TITLE: &str = "活动警示音优先级队列";
pub const COPY_NO_ACTIVE_ALERTS: &str = "当前无活动警示音";
pub const COPY_BADGE_WINNING: &str = "优先播报";
pub const COPY_BADGE_PREEMPTED: &str = "已抢占";
pub const COPY_CLEAR_ALERTS_ACTION: &str = "清空试听警示";
pub const COPY_DEFAULT_ROAD_SURFACE: &str = "平滑沥青";
pub const COPY_TEST_ALERT_NAME: &str = "定向试听警示音";
pub const COPY_DEFAULT_ALERT_PREFIX: &str = "自定义警示";

pub const COPY_SECTOR_LABELS: [&str; 8] = [
    "正前", "左前", "右前", "左侧", "右侧", "左后", "右后", "环绕",
];

pub fn sector_label(sector_index: u8) -> &'static str {
    let idx = (sector_index as usize) % COPY_SECTOR_LABELS.len();
    COPY_SECTOR_LABELS[idx]
}

pub fn priority_label(priority_rank: u8) -> &'static str {
    match priority_rank {
        4..=u8::MAX => "极高危碰撞",
        3 => "车道偏离",
        2 => "盲区告警",
        1 => "导航播报",
        0 => "座舱提示",
    }
}
