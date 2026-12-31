pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "鲸豚被动声学实时监测仪"),
    ("tab_spectrogram", "脉冲与鸣叫时频图"),
    ("tab_radar", "禁区半径态势环"),
    ("metric_click_rate", "高频脉冲计数"),
    ("metric_ici", "脉冲间隔时间"),
    ("metric_moan_ratio", "低频鸣叫信噪比"),
    ("badge_shutdown", "触发停工告警"),
    ("badge_watch", "预监测值守中"),
    ("badge_clear", "禁区声学安全"),
    ("empty_waterfall", "当前暂无鲸豚被动声学监测数据"),
];

pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比";

pub const COPY_UNIT_COUNT: &str = "次";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_RATIO: &str = "倍";

pub const COPY_LEGEND_LOW: &str = "背景海噪";
pub const COPY_LEGEND_MID: &str = "低频鸣叫";
pub const COPY_LEGEND_HIGH: &str = "齿鲸脉冲";

pub const COPY_RADAR_EXCLUSION: &str = "禁区边界";
pub const COPY_RADAR_MONITOR: &str = "监测边界";
pub const COPY_RADAR_EMPTY: &str = "当前探测范围内无鲸豚目标";

pub const COPY_CARDINAL_N: &str = "北";
pub const COPY_CARDINAL_E: &str = "东";
pub const COPY_CARDINAL_S: &str = "南";
pub const COPY_CARDINAL_W: &str = "西";

pub const COPY_FOOTER_SITE: &str = "监测海域";
pub const COPY_FOOTER_CELLS: &str = "时频栅格";
pub const COPY_FOOTER_TARGETS: &str = "追踪目标";
pub const COPY_FOOTER_BUDGET_OK: &str = "图元预算正常";

pub const FREQ_TICKS_ZH: [&str; 4] = ["0.5 千赫", "8 千赫", "32 千赫", "128 千赫"];
pub const TIME_TICKS_ZH: [&str; 4] = ["当前", "15 秒前", "30 秒前", "45 秒前"];

pub fn copy_value(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find_map(|(k, v)| if *k == key { Some(*v) } else { None })
        .unwrap_or("")
}
