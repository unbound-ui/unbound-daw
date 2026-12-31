pub const COPY_TITLE: &str = "冰川裂隙冰震与水下融冰气泡监测台";
pub const COPY_SUBTITLE: &str = "多频段 TDOA 定位 · Minnaert 气泡共振反演";
pub const COPY_PANEL_STATIONS: &str = "台阵拓扑与裂隙震源";
pub const COPY_PANEL_CRYOSEISM_BAND: &str = "裂隙冰震频段（2–250 Hz）";
pub const COPY_PANEL_BUBBLE_BAND: &str = "水下融冰气泡频段（0.5–15 kHz）";
pub const COPY_METRIC_MW: &str = "矩震级 Mw";
pub const COPY_METRIC_DEPTH: &str = "震源深度（m）";
pub const COPY_METRIC_RMS: &str = "定位残差（s）";
pub const COPY_METRIC_MINNAERT: &str = "气泡共振峰（Hz）";
pub const COPY_METRIC_RADIUS: &str = "等效气泡半径（mm）";
pub const COPY_METRIC_FLUX: &str = "基底融冰通量（kg/m²·s）";
pub const COPY_STATUS_TRIGGERED: &str = "检测到冰裂脉冲";
pub const COPY_STATUS_BUBBLE: &str = "检测到气泡破裂簇";
pub const COPY_STATUS_QUIET: &str = "背景监测平稳";
pub const COPY_EMPTY_EVENTS: &str = "暂无已定位的裂隙冰震事件";

pub const COPY_DEFAULT_SITE: &str = "未命名冰川监测站网";
pub const COPY_STATION_COUNT_PREFIX: &str = "在线台站";
pub const COPY_STATION_UNIT: &str = "座";
pub const COPY_AXIS_NORTH: &str = "北";
pub const COPY_AXIS_SOUTH: &str = "南";
pub const COPY_AXIS_EAST: &str = "东";
pub const COPY_AXIS_WEST: &str = "西";
pub const COPY_HYPOCENTER_TAG: &str = "震源定位点";
pub const COPY_DEPTH_SCALE_TITLE: &str = "深度剖面";
pub const COPY_BAND_STICK_SLIP: &str = "基底粘滑";
pub const COPY_BAND_TENSILE: &str = "表面张裂";
pub const COPY_BAND_BENDING: &str = "冰架弯曲";
pub const COPY_PEAK_MARKER_PREFIX: &str = "共振峰";
pub const COPY_FOOTER_HINT: &str =
    "多台阵冰裂冰震与水下融冰气泡双通道同步监测中，配色由主题令牌统一驱动";
pub const COPY_BUDGET_OK: &str = "图元预算合规";

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", COPY_TITLE),
    ("subtitle", COPY_SUBTITLE),
    ("panel_stations", COPY_PANEL_STATIONS),
    ("panel_cryoseism_band", COPY_PANEL_CRYOSEISM_BAND),
    ("panel_bubble_band", COPY_PANEL_BUBBLE_BAND),
    ("metric_mw", COPY_METRIC_MW),
    ("metric_depth", COPY_METRIC_DEPTH),
    ("metric_rms", COPY_METRIC_RMS),
    ("metric_minnaert", COPY_METRIC_MINNAERT),
    ("metric_radius", COPY_METRIC_RADIUS),
    ("metric_flux", COPY_METRIC_FLUX),
    ("status_triggered", COPY_STATUS_TRIGGERED),
    ("status_bubble", COPY_STATUS_BUBBLE),
    ("status_quiet", COPY_STATUS_QUIET),
    ("empty_events", COPY_EMPTY_EVENTS),
];

#[must_use]
pub fn format_mw(value: f64) -> String {
    let clamped = if value.is_finite() {
        value.clamp(-3.0, 6.0)
    } else {
        0.0
    };
    format!("{clamped:+.2}")
}

#[must_use]
pub fn format_depth_m(value: f64) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 4000.0)
    } else {
        0.0
    };
    format!("{clamped:.1} 米")
}

#[must_use]
pub fn format_rms_s(value: f64) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 9.999)
    } else {
        0.0
    };
    format!("{clamped:.4} 秒")
}

#[must_use]
pub fn format_minnaert_hz(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 20_000.0)
    } else {
        0.0
    };
    format!("{clamped:.0} 赫兹")
}

#[must_use]
pub fn format_radius_mm(value: f64) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{clamped:.2} 毫米")
}

#[must_use]
pub fn format_flux(value: f64) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 999.999)
    } else {
        0.0
    };
    format!("{clamped:.3}")
}

#[must_use]
pub fn format_station_count(count: usize) -> String {
    format!("{COPY_STATION_COUNT_PREFIX} {count} {COPY_STATION_UNIT}")
}
