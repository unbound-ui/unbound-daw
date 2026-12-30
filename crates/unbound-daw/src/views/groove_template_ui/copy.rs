use unbound_daw_core::groove_pool::GrooveGrid;

pub const COPY_PANEL_TITLE: &str = "律动模板编辑器";
pub const COPY_PANEL_SUBTITLE: &str = "调节节拍网格、摇摆比例与十六步微偏移";
pub const COPY_ACC_ROOT: &str = "律动模板编辑器面板";
pub const COPY_ACC_CANVAS: &str = "律动模板微偏移与控制画布";
pub const COPY_SECTION_GRID: &str = "节拍网格";
pub const COPY_SECTION_SWING: &str = "摇摆比例";
pub const COPY_SECTION_TIMING: &str = "时值强度";
pub const COPY_SECTION_PRESETS: &str = "律动预设";
pub const COPY_SECTION_OFFSETS: &str = "十六步微偏移";
pub const COPY_AXIS_EARLY: &str = "提前";
pub const COPY_AXIS_ON_GRID: &str = "准拍";
pub const COPY_AXIS_LATE: &str = "延迟";

pub const COPY_GRID_EIGHTH: &str = "八分";
pub const COPY_GRID_SIXTEENTH: &str = "十六分";
pub const COPY_GRID_TRIPLET: &str = "三连音";
pub const COPY_GRID_THIRTY_SECOND: &str = "三十二分";

pub const COPY_PRESET_STRAIGHT: &str = "均等直拍";
pub const COPY_PRESET_LIGHT_SWING: &str = "轻度摇摆";
pub const COPY_PRESET_MEDIUM_SWING: &str = "中度摇摆";
pub const COPY_PRESET_HEAVY_SWING: &str = "重度摇摆";
pub const COPY_PRESET_SHUFFLE: &str = "切分律动";
pub const COPY_PRESET_VINTAGE_DRUM: &str = "经典鼓机";

pub const COPY_STATUS_READY: &str = "律动模板已就绪";
pub const COPY_STATUS_GRID_CHANGED: &str = "已切换节拍网格";
pub const COPY_STATUS_SWING_DRAG: &str = "正在调整摇摆比例";
pub const COPY_STATUS_TIMING_DRAG: &str = "正在调整时值强度";
pub const COPY_STATUS_STEP_DRAG: &str = "正在调整步进微偏移";
pub const COPY_STATUS_PRESET_APPLIED: &str = "已切换律动预设";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_SECTION_GRID,
    COPY_SECTION_SWING,
    COPY_SECTION_TIMING,
    COPY_SECTION_PRESETS,
    COPY_SECTION_OFFSETS,
    COPY_AXIS_EARLY,
    COPY_AXIS_ON_GRID,
    COPY_AXIS_LATE,
    COPY_GRID_EIGHTH,
    COPY_GRID_SIXTEENTH,
    COPY_GRID_TRIPLET,
    COPY_GRID_THIRTY_SECOND,
    COPY_PRESET_STRAIGHT,
    COPY_PRESET_LIGHT_SWING,
    COPY_PRESET_MEDIUM_SWING,
    COPY_PRESET_HEAVY_SWING,
    COPY_PRESET_SHUFFLE,
    COPY_PRESET_VINTAGE_DRUM,
    COPY_STATUS_READY,
    COPY_STATUS_GRID_CHANGED,
    COPY_STATUS_SWING_DRAG,
    COPY_STATUS_TIMING_DRAG,
    COPY_STATUS_STEP_DRAG,
    COPY_STATUS_PRESET_APPLIED,
];

#[must_use]
pub const fn groove_grid_label(grid: GrooveGrid) -> &'static str {
    match grid {
        GrooveGrid::Eighth => COPY_GRID_EIGHTH,
        GrooveGrid::Sixteenth => COPY_GRID_SIXTEENTH,
        GrooveGrid::SixteenthTriplet => COPY_GRID_TRIPLET,
        GrooveGrid::ThirtySecond => COPY_GRID_THIRTY_SECOND,
    }
}

#[must_use]
pub fn format_swing_percent(percent: f32) -> String {
    let clamped = if percent.is_finite() {
        percent.clamp(50.0, 75.0)
    } else {
        50.0
    };
    format!("{:.0}%", clamped.round())
}

#[must_use]
pub fn format_timing_percent(ratio: f32) -> String {
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.0}%", (clamped * 100.0).round())
}

#[must_use]
pub fn format_step_offset_badge(step_index: usize, offset_ticks: i16) -> String {
    let step_number = step_index.saturating_add(1);
    if offset_ticks > 0 {
        format!("第{step_number}步 延迟+{offset_ticks}")
    } else if offset_ticks < 0 {
        format!("第{step_number}步 提前{offset_ticks}")
    } else {
        format!("第{step_number}步 准拍0")
    }
}
