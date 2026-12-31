use crate::views::studio_theme::DawThemeId;

pub const COPY_PANEL_TITLE: &str = "粮仓储粮害虫声学监测台";
pub const COPY_TAB_SPECTRUM: &str = "咀嚼声频谱分布";
pub const COPY_TAB_PROBE_GRID: &str = "粮堆探头覆盖图";
pub const COPY_METRIC_PULSE_RATE: &str = "咀嚼脉冲频次";
pub const COPY_METRIC_DENSITY: &str = "估算虫口密度";
pub const COPY_METRIC_MOISTURE: &str = "谷物平均含水率";
pub const COPY_METRIC_RADIUS: &str = "探头有效监听半径";
pub const COPY_BADGE_PEST_FREE: &str = "基本无虫";
pub const COPY_BADGE_LIGHT: &str = "轻度害虫";
pub const COPY_BADGE_MODERATE: &str = "中度害虫";
pub const COPY_BADGE_SEVERE: &str = "重度害虫";
pub const COPY_EMPTY_TELEMETRY: &str = "当前暂无粮堆害虫声学采集数据";

pub const COPY_EMPTY_SILO_NAME: &str = "未命名浅圆仓";
pub const COPY_BAND_LOW_CRAWL: &str = "低频爬行带";
pub const COPY_BAND_MID_CHEW: &str = "中频咀嚼主带";
pub const COPY_BAND_HIGH_FRACTURE: &str = "高频咬壳带";
pub const COPY_FOOTER_HINT: &str = "声学阵元实时轮询，四主题令牌一致渲染";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("tab_spectrum", COPY_TAB_SPECTRUM),
    ("tab_probe_grid", COPY_TAB_PROBE_GRID),
    ("metric_pulse_rate", COPY_METRIC_PULSE_RATE),
    ("metric_density", COPY_METRIC_DENSITY),
    ("metric_moisture", COPY_METRIC_MOISTURE),
    ("metric_radius", COPY_METRIC_RADIUS),
    ("badge_pest_free", COPY_BADGE_PEST_FREE),
    ("badge_light", COPY_BADGE_LIGHT),
    ("badge_moderate", COPY_BADGE_MODERATE),
    ("badge_severe", COPY_BADGE_SEVERE),
    ("empty_telemetry", COPY_EMPTY_TELEMETRY),
];

pub fn theme_label_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}
