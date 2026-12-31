use super::GranularPadMode;

pub const COPY_ACC_ROOT: &str = "颗粒云触控垫悬浮监测面板";
pub const COPY_ACC_CANVAS: &str = "颗粒云二维触控垫、活跃粒子分布与参数快捷控制画布";
pub const COPY_PANEL_TITLE: &str = "颗粒云触控垫监测";
pub const COPY_PANEL_SUBTITLE: &str =
    "拖动二维触控垫实时塑形位置、散布与颗粒密度，支持一键冻结与脉冲触发";

pub const COPY_SECTION_PAD: &str = "二维触控坐标域";
pub const COPY_SECTION_METRICS: &str = "核心参数读数";
pub const COPY_SECTION_CONTROLS: &str = "快捷演奏控制";

pub const COPY_AXIS_X: &str = "横轴：采样位置";
pub const COPY_AXIS_Y: &str = "纵轴：颗粒密度";

pub const COPY_METRIC_POSITION: &str = "采样位置";
pub const COPY_METRIC_DENSITY: &str = "颗粒密度";
pub const COPY_METRIC_SIZE: &str = "颗粒时长";
pub const COPY_METRIC_PITCH: &str = "音高偏移";
pub const COPY_METRIC_SPREAD: &str = "坐标散布";
pub const COPY_METRIC_WIDTH: &str = "立体声宽";
pub const COPY_METRIC_MIX: &str = "干湿混合";
pub const COPY_METRIC_GRAINS: &str = "活跃颗粒";

pub const COPY_MODE_CLOUD: &str = "云团漫游";
pub const COPY_MODE_FREEZE: &str = "纹理定格";
pub const COPY_MODE_BURST: &str = "脉冲喷发";
pub const COPY_MODE_SHIMMER: &str = "微光泛音";

pub const COPY_STATE_ACTIVE: &str = "合成运行中";
pub const COPY_STATE_IDLE: &str = "已静音待机";
pub const COPY_STATE_FROZEN: &str = "纹理已冻结";

pub const COPY_BTN_FREEZE: &str = "冻结纹理";
pub const COPY_BTN_UNFREEZE: &str = "解除冻结";
pub const COPY_BTN_ACTIVE_ON: &str = "暂停引擎";
pub const COPY_BTN_ACTIVE_OFF: &str = "启用引擎";
pub const COPY_BTN_BURST: &str = "触发脉冲";
pub const COPY_BTN_MODE: &str = "切换模式";
pub const COPY_BTN_RESET: &str = "复位中心";

pub const COPY_STATUS_READY: &str = "触控垫就绪，可在坐标域内拖动光标调整颗粒云形态";
pub const COPY_STATUS_FROZEN: &str = "当前已锁定采样位置，仅保留颗粒包络与立体声调制";
pub const COPY_STATUS_BURST: &str = "已激发脉冲颗粒簇，注意观察峰值与立体声扩散";

pub const COPY_UNIT_PERCENT: &str = "％";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_SEMITONE: &str = "半音";
pub const COPY_UNIT_COUNT: &str = "颗";
pub const COPY_PREFIX_MODE: &str = "模式";
pub const COPY_PREFIX_TRIGGER: &str = "脉冲";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_PAD,
    COPY_SECTION_METRICS,
    COPY_SECTION_CONTROLS,
    COPY_AXIS_X,
    COPY_AXIS_Y,
    COPY_METRIC_POSITION,
    COPY_METRIC_DENSITY,
    COPY_METRIC_SIZE,
    COPY_METRIC_PITCH,
    COPY_METRIC_SPREAD,
    COPY_METRIC_WIDTH,
    COPY_METRIC_MIX,
    COPY_METRIC_GRAINS,
    COPY_MODE_CLOUD,
    COPY_MODE_FREEZE,
    COPY_MODE_BURST,
    COPY_MODE_SHIMMER,
    COPY_STATE_ACTIVE,
    COPY_STATE_IDLE,
    COPY_STATE_FROZEN,
    COPY_BTN_FREEZE,
    COPY_BTN_UNFREEZE,
    COPY_BTN_ACTIVE_ON,
    COPY_BTN_ACTIVE_OFF,
    COPY_BTN_BURST,
    COPY_BTN_MODE,
    COPY_BTN_RESET,
    COPY_STATUS_READY,
    COPY_STATUS_FROZEN,
    COPY_STATUS_BURST,
    COPY_UNIT_PERCENT,
    COPY_UNIT_MS,
    COPY_UNIT_SEMITONE,
    COPY_UNIT_COUNT,
    COPY_PREFIX_MODE,
    COPY_PREFIX_TRIGGER,
];

#[must_use]
pub const fn mode_label(mode: GranularPadMode) -> &'static str {
    match mode {
        GranularPadMode::Cloud => COPY_MODE_CLOUD,
        GranularPadMode::Freeze => COPY_MODE_FREEZE,
        GranularPadMode::Burst => COPY_MODE_BURST,
        GranularPadMode::Shimmer => COPY_MODE_SHIMMER,
    }
}

#[must_use]
pub const fn engine_state_label(active: bool, frozen: bool) -> &'static str {
    if !active {
        COPY_STATE_IDLE
    } else if frozen {
        COPY_STATE_FROZEN
    } else {
        COPY_STATE_ACTIVE
    }
}

#[must_use]
pub const fn freeze_button_label(frozen: bool) -> &'static str {
    if frozen {
        COPY_BTN_UNFREEZE
    } else {
        COPY_BTN_FREEZE
    }
}

#[must_use]
pub const fn active_button_label(active: bool) -> &'static str {
    if active {
        COPY_BTN_ACTIVE_ON
    } else {
        COPY_BTN_ACTIVE_OFF
    }
}

#[must_use]
pub fn format_percent(unit: f32) -> String {
    let pct = (unit.clamp(0.0, 1.0) * 100.0).round() as i32;
    format!("{pct}{COPY_UNIT_PERCENT}")
}

#[must_use]
pub fn format_ms(ms: f32) -> String {
    let clamped = if ms.is_finite() {
        ms.clamp(1.0, 2000.0)
    } else {
        1.0
    };
    let rounded = clamped.round() as i32;
    format!("{rounded}{COPY_UNIT_MS}")
}

#[must_use]
pub fn format_semitones(semi: f32) -> String {
    let clamped = if semi.is_finite() {
        semi.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    if clamped.abs() < 0.05 {
        format!("0.0{COPY_UNIT_SEMITONE}")
    } else if clamped > 0.0 {
        format!("+{clamped:.1}{COPY_UNIT_SEMITONE}")
    } else {
        format!("{clamped:.1}{COPY_UNIT_SEMITONE}")
    }
}

#[must_use]
pub fn format_grain_count(count: usize) -> String {
    format!("{count}{COPY_UNIT_COUNT}")
}
