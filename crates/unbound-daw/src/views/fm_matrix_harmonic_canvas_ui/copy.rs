use crate::views::fm_matrix_harmonic_canvas_ui::state::CanvasModMode;
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "通零调频与加性谐波主画布容器";
pub const COPY_ACC_CANVAS: &str = "通零调频算子矩阵与谐波频谱绘制区域";

pub const COPY_VIEW_TITLE: &str = "通零调频与加性谐波主画布";
pub const COPY_VIEW_SUBTITLE: &str = "八算子拓扑调制矩阵 · 百二十八谐波共振峰 · 实时相位示波";

pub const COPY_SECTION_MATRIX: &str = "算子调制矩阵";
pub const COPY_MATRIX_HINT: &str = "对角线为自反馈 · 点击调节深度";
pub const COPY_COL_CARRIER: &str = "载波输出";
pub const COPY_BADGE_SELF_FEEDBACK: &str = "自反馈";
pub const COPY_LEGEND_POS_MOD: &str = "正向调制";
pub const COPY_LEGEND_NEG_MOD: &str = "反向调制";
pub const COPY_LEGEND_FEEDBACK: &str = "自反馈环";
pub const COPY_LEGEND_CARRIER: &str = "载波输出";

pub const COPY_SECTION_HARMONIC: &str = "谐波频谱与共振峰";
pub const COPY_LABEL_FORMANT_SHIFT: &str = "共振峰移位";
pub const COPY_LABEL_PRISM: &str = "谐波棱镜";
pub const COPY_LABEL_FORMANT_HANDLE: &str = "共振峰中心";
pub const COPY_AXIS_HARMONIC_1: &str = "一倍";
pub const COPY_AXIS_HARMONIC_16: &str = "十六";
pub const COPY_AXIS_HARMONIC_64: &str = "六四";
pub const COPY_AXIS_HARMONIC_128: &str = "百二八";

pub const COPY_SECTION_SCOPE: &str = "实时相位示波";
pub const COPY_SCOPE_AXIS_L: &str = "左声道";
pub const COPY_SCOPE_AXIS_R: &str = "右声道";
pub const COPY_SCOPE_IN_PHASE: &str = "同相";
pub const COPY_SCOPE_ANTI_PHASE: &str = "反相";
pub const COPY_LABEL_ACTIVE_VOICES: &str = "活跃复音";
pub const COPY_LABEL_PEAK_L: &str = "左峰值";
pub const COPY_LABEL_PEAK_R: &str = "右峰值";
pub const COPY_LABEL_FORMANT_Q: &str = "共振峰品质";

pub const COPY_OPERATOR_SHORT: [&str; 8] = ["算1", "算2", "算3", "算4", "算5", "算6", "算7", "算8"];

pub const COPY_OPERATOR_FULL: [&str; 8] = [
    "算子一",
    "算子二",
    "算子三",
    "算子四",
    "算子五",
    "算子六",
    "算子七",
    "算子八",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_SECTION_MATRIX,
    COPY_MATRIX_HINT,
    COPY_COL_CARRIER,
    COPY_BADGE_SELF_FEEDBACK,
    COPY_LEGEND_POS_MOD,
    COPY_LEGEND_NEG_MOD,
    COPY_LEGEND_FEEDBACK,
    COPY_LEGEND_CARRIER,
    COPY_SECTION_HARMONIC,
    COPY_LABEL_FORMANT_SHIFT,
    COPY_LABEL_PRISM,
    COPY_LABEL_FORMANT_HANDLE,
    COPY_AXIS_HARMONIC_1,
    COPY_AXIS_HARMONIC_16,
    COPY_AXIS_HARMONIC_64,
    COPY_AXIS_HARMONIC_128,
    COPY_SECTION_SCOPE,
    COPY_SCOPE_AXIS_L,
    COPY_SCOPE_AXIS_R,
    COPY_SCOPE_IN_PHASE,
    COPY_SCOPE_ANTI_PHASE,
    COPY_LABEL_ACTIVE_VOICES,
    COPY_LABEL_PEAK_L,
    COPY_LABEL_PEAK_R,
    COPY_LABEL_FORMANT_Q,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色工作台",
        DawThemeId::Light => "浅色工作台",
        DawThemeId::WarmAnalog => "暖模拟台",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub const fn mod_mode_short_zh(mode: CanvasModMode) -> &'static str {
    match mode {
        CanvasModMode::PhaseMod => "相位",
        CanvasModMode::ThruZeroLinearFm => "通零",
        CanvasModMode::RingMod => "环形",
    }
}

#[must_use]
pub const fn mod_mode_full_zh(mode: CanvasModMode) -> &'static str {
    match mode {
        CanvasModMode::PhaseMod => "相位调制",
        CanvasModMode::ThruZeroLinearFm => "通零调频",
        CanvasModMode::RingMod => "环形调制",
    }
}

#[must_use]
pub const fn operator_short_zh(op: u8) -> &'static str {
    match op {
        0 => COPY_OPERATOR_SHORT[0],
        1 => COPY_OPERATOR_SHORT[1],
        2 => COPY_OPERATOR_SHORT[2],
        3 => COPY_OPERATOR_SHORT[3],
        4 => COPY_OPERATOR_SHORT[4],
        5 => COPY_OPERATOR_SHORT[5],
        6 => COPY_OPERATOR_SHORT[6],
        _ => COPY_OPERATOR_SHORT[7],
    }
}

#[must_use]
pub const fn operator_full_zh(op: u8) -> &'static str {
    match op {
        0 => COPY_OPERATOR_FULL[0],
        1 => COPY_OPERATOR_FULL[1],
        2 => COPY_OPERATOR_FULL[2],
        3 => COPY_OPERATOR_FULL[3],
        4 => COPY_OPERATOR_FULL[4],
        5 => COPY_OPERATOR_FULL[5],
        6 => COPY_OPERATOR_FULL[6],
        _ => COPY_OPERATOR_FULL[7],
    }
}

#[must_use]
pub fn format_selected_op_badge_zh(op: u8, mode: CanvasModMode) -> String {
    format!("当前{} · {}", operator_full_zh(op), mod_mode_full_zh(mode))
}

#[must_use]
pub fn format_active_voices_zh(active: u8, max_voices: u8) -> String {
    format!("{} {active}/{max_voices}", COPY_LABEL_ACTIVE_VOICES)
}

#[must_use]
pub fn format_formant_shift_zh(semitones: f32) -> String {
    let clamped = if semitones.is_finite() {
        semitones.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    format!("{COPY_LABEL_FORMANT_SHIFT} {clamped:+.1} 半音")
}

#[must_use]
pub fn format_prism_amount_zh(prism: f32) -> String {
    let clamped = if prism.is_finite() {
        prism.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as i32;
    format!("{COPY_LABEL_PRISM} {pct:+}%")
}

#[must_use]
pub fn format_peak_db_zh(label: &str, db: f32) -> String {
    let clamped = if db.is_finite() {
        db.clamp(-96.0, 12.0)
    } else {
        -96.0
    };
    format!("{label} {clamped:+.1} 分贝")
}

#[must_use]
pub fn format_formant_q_zh(q: f32) -> String {
    let clamped = if q.is_finite() {
        q.clamp(0.5, 16.0)
    } else {
        1.0
    };
    format!("{COPY_LABEL_FORMANT_Q} {clamped:.1}")
}

#[must_use]
pub fn format_carrier_pct_zh(mix: f32) -> String {
    let clamped = if mix.is_finite() {
        mix.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clamped * 100.0).round() as u32;
    format!("{pct}%")
}
