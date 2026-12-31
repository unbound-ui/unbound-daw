pub const COPY_PANEL_TITLE: &str = "晶圆化学机械抛光端点监测台";
pub const COPY_TAB_ENDPOINT_TRAJECTORY: &str = "端点轨迹与晶圆分区";
pub const COPY_TAB_SCRATCH_SPECTRUM: &str = "高频声谱与划伤冲击";
pub const COPY_METRIC_ENDPOINT_CONFIDENCE: &str = "端点判定置信度";
pub const COPY_METRIC_OVERPOLISH_COUNTDOWN: &str = "过抛剩余倒计时";
pub const COPY_METRIC_HF_LF_RATIO: &str = "高低频带能量比";
pub const COPY_METRIC_SCRATCH_RISK: &str = "微划伤风险评分";

pub const COPY_STATE_RAMP_UP: &str = "升压起抛";
pub const COPY_STATE_STEADY_POLISH: &str = "稳态抛光";
pub const COPY_STATE_TRANSITION_APPROACHING: &str = "临近端点过渡";
pub const COPY_STATE_ENDPOINT_REACHED: &str = "端点已检出";
pub const COPY_STATE_OVERPOLISH_WINDOW: &str = "过抛控制窗";
pub const COPY_STATE_ABORTED: &str = "异常中止";

pub const COPY_LAYER_COPPER_BULK: &str = "铜主膜层";
pub const COPY_LAYER_BARRIER_TAN: &str = "氮化钽阻挡层";
pub const COPY_LAYER_STI_OXIDE: &str = "浅槽隔离氧化层";
pub const COPY_LAYER_ILD: &str = "层间介质层";
pub const COPY_LAYER_TUNGSTEN_PLUG: &str = "钨插塞膜层";

pub const COPY_BADGE_SCRATCH_ALERT: &str = "检出微划伤冲击";
pub const COPY_BADGE_SCRATCH_CLEAR: &str = "抛光界面无划伤";
pub const COPY_EMPTY_TELEMETRY: &str = "当前暂无晶圆抛光声发射采集数据";

pub const COPY_SUBTITLE: &str = "膜层摩擦声发射端点判定与团聚颗粒微划伤在线监测";
pub const COPY_DEFAULT_CHAMBER_NAME: &str = "三百毫米双盘抛光腔室";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_THEME_WARM_ANALOG: &str = "暖模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比";
pub const COPY_LEGEND_STEADY: &str = "稳态正常";
pub const COPY_LEGEND_TRANSITION: &str = "临近过渡";
pub const COPY_LEGEND_OVERPOLISH: &str = "过抛关注";
pub const COPY_LEGEND_SCRATCH: &str = "划伤告警";
pub const COPY_WAFER_CENTER_LABEL: &str = "抛光垫磨损";
pub const COPY_TREND_STRIP_TITLE: &str = "摩擦声发射均方根与端点阶跃曲线";
pub const COPY_ENDPOINT_THRESHOLD_LABEL: &str = "端点阶跃阈值";
pub const COPY_OVERPOLISH_BAR_LABEL: &str = "过抛时间窗进度";
pub const COPY_SCRATCH_THRESHOLD_LABEL: &str = "划伤峭度警戒线";
pub const COPY_BAND_FRICTION_LOW: &str = "低频摩擦段";
pub const COPY_BAND_STICK_SLIP: &str = "粘滑颤振段";
pub const COPY_BAND_BARRIER_MID: &str = "阻挡过渡段";
pub const COPY_BAND_SCRATCH_HIGH: &str = "高频划伤段";
pub const COPY_PAD_WEAR_SUMMARY_LABEL: &str = "修整器与抛光垫寿命衰减指示";
pub const COPY_ZONE_COUNT_PREFIX: &str = "晶圆分区";
pub const COPY_ZONE_COUNT_UNIT: &str = "区";
pub const COPY_SCRATCH_COUNT_PREFIX: &str = "划伤脉冲";
pub const COPY_SCRATCH_COUNT_UNIT: &str = "次";
pub const COPY_FOOTER_HINT: &str =
    "晶圆化学机械抛光声发射端点实时监测与微划伤诊断，配色由主题令牌统一驱动";
pub const COPY_BUDGET_OK: &str = "图元预算合规";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("tab_endpoint_trajectory", COPY_TAB_ENDPOINT_TRAJECTORY),
    ("tab_scratch_spectrum", COPY_TAB_SCRATCH_SPECTRUM),
    (
        "metric_endpoint_confidence",
        COPY_METRIC_ENDPOINT_CONFIDENCE,
    ),
    (
        "metric_overpolish_countdown",
        COPY_METRIC_OVERPOLISH_COUNTDOWN,
    ),
    ("metric_hf_lf_ratio", COPY_METRIC_HF_LF_RATIO),
    ("metric_scratch_risk", COPY_METRIC_SCRATCH_RISK),
    ("state_ramp_up", COPY_STATE_RAMP_UP),
    ("state_steady_polish", COPY_STATE_STEADY_POLISH),
    (
        "state_transition_approaching",
        COPY_STATE_TRANSITION_APPROACHING,
    ),
    ("state_endpoint_reached", COPY_STATE_ENDPOINT_REACHED),
    ("state_overpolish_window", COPY_STATE_OVERPOLISH_WINDOW),
    ("state_aborted", COPY_STATE_ABORTED),
    ("layer_copper_bulk", COPY_LAYER_COPPER_BULK),
    ("layer_barrier_tan", COPY_LAYER_BARRIER_TAN),
    ("layer_sti_oxide", COPY_LAYER_STI_OXIDE),
    ("layer_ild", COPY_LAYER_ILD),
    ("layer_tungsten_plug", COPY_LAYER_TUNGSTEN_PLUG),
    ("badge_scratch_alert", COPY_BADGE_SCRATCH_ALERT),
    ("badge_scratch_clear", COPY_BADGE_SCRATCH_CLEAR),
    ("empty_telemetry", COPY_EMPTY_TELEMETRY),
];

#[must_use]
pub fn format_confidence_pct(value: f32) -> String {
    let clamped = if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{clamped:.1}%")
}

#[must_use]
pub fn format_overpolish_countdown_ms(remaining_ms: u64) -> String {
    let clamped = remaining_ms.min(999_999);
    format!("{clamped} 毫秒")
}

#[must_use]
pub fn format_hf_lf_ratio(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 99.99)
    } else {
        0.0
    };
    format!("{clamped:.2} 倍")
}

#[must_use]
pub fn format_scratch_risk(score: f32) -> String {
    let clamped = if score.is_finite() {
        score.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{clamped:.1} 分")
}

#[must_use]
pub fn format_pad_wear_pct(index: f32) -> String {
    let clamped = if index.is_finite() {
        index.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.1}%", clamped * 100.0)
}

#[must_use]
pub fn format_zone_count(count: usize) -> String {
    format!("{COPY_ZONE_COUNT_PREFIX} {count} {COPY_ZONE_COUNT_UNIT}")
}

#[must_use]
pub fn format_scratch_burst_count(count: u16) -> String {
    format!("{COPY_SCRATCH_COUNT_PREFIX} {count} {COPY_SCRATCH_COUNT_UNIT}")
}
