use crate::views::organ_drawbar_rotary_canvas_ui::state::OrganCanvasRotarySpeed;
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "音轮风琴与旋转箱体主画布";
pub const COPY_VIEW_SUBTITLE: &str = "九拉杆音栓与谐波频谱、顶视双转子箱体及电子管分频响应";
pub const COPY_FOOTER_HINT: &str =
    "点击或拖动拉杆调节档位 · 点击音箱切换转速 · 拖动拾音角区域调节麦克风夹角";

pub const COPY_DRAWBAR_PANEL_TITLE: &str = "九拉杆音栓与九路谐波频谱";
pub const COPY_DRAWBAR_GROUP_BASS: &str = "低音基频组";
pub const COPY_DRAWBAR_GROUP_OCTAVE: &str = "八度主音组";
pub const COPY_DRAWBAR_GROUP_FRACTION: &str = "分数泛音组";
pub const COPY_HARMONIC_LEGEND: &str = "实时谐波能量";
pub const COPY_STEP_PREFIX: &str = "档位";

pub const COPY_ROTARY_PANEL_TITLE: &str = "顶视双转子旋转音箱";
pub const COPY_ROTARY_HORN_LABEL: &str = "高频号角";
pub const COPY_ROTARY_DRUM_LABEL: &str = "低频鼓转子";
pub const COPY_ROTARY_MIC_LABEL: &str = "双麦拾音角";
pub const COPY_ROTARY_SPEED_STOP: &str = "静止制动";
pub const COPY_ROTARY_SPEED_SLOW: &str = "慢速合唱";
pub const COPY_ROTARY_SPEED_FAST: &str = "快速颤音";

pub const COPY_TUBE_PANEL_TITLE: &str = "电子管传输与分频频响";
pub const COPY_TUBE_LEGEND_TRANSFER: &str = "电子管传输";
pub const COPY_TUBE_LEGEND_HORN_HP: &str = "号角高通";
pub const COPY_TUBE_LEGEND_DRUM_LP: &str = "低音低通";
pub const COPY_TUBE_METER_L: &str = "左";
pub const COPY_TUBE_METER_R: &str = "右";
pub const COPY_TUBE_CLIP_LABEL: &str = "过载";
pub const COPY_TUBE_SAFE_LABEL: &str = "正常";
pub const COPY_TUBE_DRIVE_PREFIX: &str = "驱动";
pub const COPY_TUBE_SAT_PREFIX: &str = "饱和";

pub const COPY_DRAWBAR_FOOTAGES: [&str; 9] = [
    "16尺", "5⅓尺", "8尺", "4尺", "2⅔尺", "2尺", "1⅗尺", "1⅓尺", "1尺",
];

pub const COPY_DRAWBAR_HARMONICS: [&str; 9] = [
    "基1", "基2", "基3", "基4", "基5", "基6", "基7", "基8", "基9",
];

pub const COPY_ACC_ROOT: &str = "音轮风琴与旋转箱体主画布容器";
pub const COPY_ACC_CANVAS: &str = "交互式九拉杆音栓、谐波频谱、顶视双转子音箱与电子管分频画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_DRAWBAR_PANEL_TITLE,
    COPY_DRAWBAR_GROUP_BASS,
    COPY_DRAWBAR_GROUP_OCTAVE,
    COPY_DRAWBAR_GROUP_FRACTION,
    COPY_HARMONIC_LEGEND,
    COPY_STEP_PREFIX,
    COPY_ROTARY_PANEL_TITLE,
    COPY_ROTARY_HORN_LABEL,
    COPY_ROTARY_DRUM_LABEL,
    COPY_ROTARY_MIC_LABEL,
    COPY_ROTARY_SPEED_STOP,
    COPY_ROTARY_SPEED_SLOW,
    COPY_ROTARY_SPEED_FAST,
    COPY_TUBE_PANEL_TITLE,
    COPY_TUBE_LEGEND_TRANSFER,
    COPY_TUBE_LEGEND_HORN_HP,
    COPY_TUBE_LEGEND_DRUM_LP,
    COPY_TUBE_METER_L,
    COPY_TUBE_METER_R,
    COPY_TUBE_CLIP_LABEL,
    COPY_TUBE_SAFE_LABEL,
    COPY_TUBE_DRIVE_PREFIX,
    COPY_TUBE_SAT_PREFIX,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "暗夜工作室",
        DawThemeId::Light => "日光工作室",
        DawThemeId::WarmAnalog => "暖模拟硬件",
        DawThemeId::HighContrast => "高对比无障碍",
    }
}

#[must_use]
pub const fn rotary_speed_label_zh(speed: OrganCanvasRotarySpeed) -> &'static str {
    match speed {
        OrganCanvasRotarySpeed::BrakeStop => COPY_ROTARY_SPEED_STOP,
        OrganCanvasRotarySpeed::ChoraleSlow => COPY_ROTARY_SPEED_SLOW,
        OrganCanvasRotarySpeed::TremoloFast => COPY_ROTARY_SPEED_FAST,
    }
}

#[must_use]
pub const fn manual_name_zh(index: u8) -> &'static str {
    match index {
        0 => "上层键盘",
        1 => "下层键盘",
        _ => "脚键盘",
    }
}

#[must_use]
pub const fn drawbar_footage_zh(index: usize) -> &'static str {
    if index < COPY_DRAWBAR_FOOTAGES.len() {
        COPY_DRAWBAR_FOOTAGES[index]
    } else {
        COPY_DRAWBAR_FOOTAGES[8]
    }
}

#[must_use]
pub fn format_horn_rpm_zh(rpm: f32) -> String {
    let v = if rpm.is_finite() {
        rpm.clamp(0.0, 999.0)
    } else {
        0.0
    };
    format!("号角 {v:.0} 转/分")
}

#[must_use]
pub fn format_drum_rpm_zh(rpm: f32) -> String {
    let v = if rpm.is_finite() {
        rpm.clamp(0.0, 999.0)
    } else {
        0.0
    };
    format!("低音鼓 {v:.0} 转/分")
}

#[must_use]
pub fn format_mic_angle_zh(deg: f32) -> String {
    let v = if deg.is_finite() {
        deg.clamp(15.0, 180.0)
    } else {
        90.0
    };
    format!("拾音夹角 {v:.0} 度")
}

#[must_use]
pub fn format_crossover_hz_zh(hz: f32) -> String {
    let v = if hz.is_finite() {
        hz.clamp(200.0, 3_000.0)
    } else {
        800.0
    };
    format!("分频 {v:.0} 赫兹")
}

#[must_use]
pub fn format_tube_drive_zh(drive_db: f32) -> String {
    let v = if drive_db.is_finite() {
        drive_db.clamp(0.0, 36.0)
    } else {
        0.0
    };
    format!("驱动 +{v:.1} 分贝")
}

#[must_use]
pub fn format_saturation_pct_zh(ratio: f32) -> String {
    let v = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };
    format!("饱和 {v:.0}%")
}

#[must_use]
pub fn format_drawbar_summary_zh(index: usize, step: u8) -> String {
    format!(
        "当前拉杆：{} · 档位 {}",
        drawbar_footage_zh(index),
        step.min(8)
    )
}
