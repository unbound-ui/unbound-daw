use crate::views::multitap_delay_canvas_ui::state::{CanvasRhythmPreset, CanvasTimeDisplayMode};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "多抽头延迟主画布工作区";
pub const COPY_ACC_CANVAS: &str = "多抽头延迟交互画布";
pub const COPY_VIEW_TITLE: &str = "多抽头延迟与调制主画布";
pub const COPY_VIEW_SUBTITLE: &str = "十六抽头节拍脉冲时间轴 · 反馈滤波频响 · 立体声相位监视";

pub const COPY_SECTION_TIMELINE: &str = "十六抽头节拍时间轴";
pub const COPY_SECTION_FILTER: &str = "反馈滤波频响";
pub const COPY_SECTION_PHASE: &str = "立体声相位监视";

pub const COPY_MODE_TEMPO_SYNC: &str = "节拍同步";
pub const COPY_MODE_MILLISECONDS: &str = "毫秒自由";

pub const COPY_RHYTHM_STRAIGHT: &str = "均匀网格";
pub const COPY_RHYTHM_DOTTED: &str = "附点切分";
pub const COPY_RHYTHM_TRIPLET: &str = "三连音级联";
pub const COPY_RHYTHM_CRESCENDO: &str = "渐强铺陈";
pub const COPY_RHYTHM_DECRESCENDO: &str = "渐弱尾韵";
pub const COPY_RHYTHM_GOLDEN_ACCEL: &str = "黄金加速";
pub const COPY_RHYTHM_GOLDEN_RIT: &str = "黄金减速";
pub const COPY_RHYTHM_PINGPONG: &str = "乒乓复节奏";

pub const COPY_LABEL_POLARITY_NORMAL: &str = "正";
pub const COPY_LABEL_POLARITY_INVERTED: &str = "反";
pub const COPY_LABEL_POLARITY_FULL_NORMAL: &str = "正常相位";
pub const COPY_LABEL_POLARITY_FULL_INVERTED: &str = "极性反相";
pub const COPY_LABEL_ENABLED: &str = "启用";
pub const COPY_LABEL_MUTED: &str = "静音";
pub const COPY_LABEL_PAN: &str = "声像";
pub const COPY_LABEL_PAN_CENTER: &str = "居中";
pub const COPY_LABEL_DIFFUSION: &str = "扩散度";
pub const COPY_LABEL_CORRELATION: &str = "相关度";
pub const COPY_LABEL_DUCKING: &str = "闪避压低";
pub const COPY_LABEL_LOW_CUT: &str = "低切";
pub const COPY_LABEL_HIGH_CUT: &str = "高切";
pub const COPY_LABEL_RESONANCE: &str = "谐振";

pub const COPY_SCOPE_AXIS_L: &str = "左声道";
pub const COPY_SCOPE_AXIS_R: &str = "右声道";
pub const COPY_SCOPE_IN_PHASE: &str = "同相";
pub const COPY_SCOPE_ANTI_PHASE: &str = "反相";

pub const COPY_FOOTER_HINT: &str =
    "拖动抽头脉冲调节延迟与增益 · 点击编号启停 · 点击极性徽章切换反相 · 拖动滤波控制点塑形频响";

pub const COPY_FREQ_TICKS: [&str; 6] = [
    "20 赫兹",
    "100 赫兹",
    "500 赫兹",
    "2 千赫",
    "8 千赫",
    "20 千赫",
];

pub const COPY_TIMELINE_SYNC_TICKS: [&str; 5] = ["0 拍", "1 拍", "2 拍", "3 拍", "4 拍"];
pub const COPY_TIMELINE_MS_TICKS: [&str; 5] =
    ["0 毫秒", "500 毫秒", "1000 毫秒", "1500 毫秒", "2000 毫秒"];

pub const COPY_DB_TICKS: [&str; 4] = ["0 分贝", "-12 分贝", "-24 分贝", "-36 分贝"];
pub const COPY_FILTER_DB_TICKS: [&str; 4] = ["+12 分贝", "0 分贝", "-12 分贝", "-24 分贝"];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_SECTION_TIMELINE,
    COPY_SECTION_FILTER,
    COPY_SECTION_PHASE,
    COPY_MODE_TEMPO_SYNC,
    COPY_MODE_MILLISECONDS,
    COPY_RHYTHM_STRAIGHT,
    COPY_RHYTHM_DOTTED,
    COPY_RHYTHM_TRIPLET,
    COPY_RHYTHM_CRESCENDO,
    COPY_RHYTHM_DECRESCENDO,
    COPY_RHYTHM_GOLDEN_ACCEL,
    COPY_RHYTHM_GOLDEN_RIT,
    COPY_RHYTHM_PINGPONG,
    COPY_LABEL_POLARITY_NORMAL,
    COPY_LABEL_POLARITY_INVERTED,
    COPY_LABEL_POLARITY_FULL_NORMAL,
    COPY_LABEL_POLARITY_FULL_INVERTED,
    COPY_LABEL_ENABLED,
    COPY_LABEL_MUTED,
    COPY_LABEL_PAN,
    COPY_LABEL_PAN_CENTER,
    COPY_LABEL_DIFFUSION,
    COPY_LABEL_CORRELATION,
    COPY_LABEL_DUCKING,
    COPY_LABEL_LOW_CUT,
    COPY_LABEL_HIGH_CUT,
    COPY_LABEL_RESONANCE,
    COPY_SCOPE_AXIS_L,
    COPY_SCOPE_AXIS_R,
    COPY_SCOPE_IN_PHASE,
    COPY_SCOPE_ANTI_PHASE,
    COPY_FOOTER_HINT,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色录音室",
        DawThemeId::Light => "浅色日光",
        DawThemeId::WarmAnalog => "暖模拟硬件",
        DawThemeId::HighContrast => "高对比无障碍",
    }
}

#[must_use]
pub const fn time_mode_label_zh(mode: CanvasTimeDisplayMode) -> &'static str {
    match mode {
        CanvasTimeDisplayMode::TempoSync => COPY_MODE_TEMPO_SYNC,
        CanvasTimeDisplayMode::Milliseconds => COPY_MODE_MILLISECONDS,
    }
}

#[must_use]
pub const fn rhythm_preset_label_zh(preset: CanvasRhythmPreset) -> &'static str {
    match preset {
        CanvasRhythmPreset::StraightGrid => COPY_RHYTHM_STRAIGHT,
        CanvasRhythmPreset::DottedSyncopation => COPY_RHYTHM_DOTTED,
        CanvasRhythmPreset::TripletCascade => COPY_RHYTHM_TRIPLET,
        CanvasRhythmPreset::CrescendoBuild => COPY_RHYTHM_CRESCENDO,
        CanvasRhythmPreset::DecrescendoTail => COPY_RHYTHM_DECRESCENDO,
        CanvasRhythmPreset::GoldenRatioAccelerando => COPY_RHYTHM_GOLDEN_ACCEL,
        CanvasRhythmPreset::GoldenRatioRitardando => COPY_RHYTHM_GOLDEN_RIT,
        CanvasRhythmPreset::PingPongPolyrhythm => COPY_RHYTHM_PINGPONG,
    }
}

#[must_use]
pub fn format_active_taps_zh(active: usize, total: usize) -> String {
    format!("启用抽头 {active}/{total}")
}

#[must_use]
pub fn format_tap_title_zh(tap_index: u8, enabled: bool) -> String {
    let status = if enabled {
        COPY_LABEL_ENABLED
    } else {
        COPY_LABEL_MUTED
    };
    format!("抽头 {} · {status}", usize::from(tap_index) + 1)
}

#[must_use]
pub fn format_tap_delay_zh(mode: CanvasTimeDisplayMode, delay_norm: f32, delay_ms: f32) -> String {
    let clean_ms = if delay_ms.is_finite() {
        delay_ms.clamp(0.0, 2000.0)
    } else {
        0.0
    };
    match mode {
        CanvasTimeDisplayMode::TempoSync => {
            let clean_norm = if delay_norm.is_finite() {
                delay_norm.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let beats = clean_norm * 4.0;
            format!("时值 {beats:.2} 拍（{clean_ms:.0} 毫秒）")
        }
        CanvasTimeDisplayMode::Milliseconds => format!("延迟 {clean_ms:.1} 毫秒"),
    }
}

#[must_use]
pub fn format_tap_gain_zh(gain_db: f32) -> String {
    let clean = if gain_db.is_finite() {
        gain_db.clamp(-36.0, 0.0)
    } else {
        -36.0
    };
    format!("增益 {clean:+.1} 分贝")
}

#[must_use]
pub fn format_tap_pan_zh(pan: f32) -> String {
    let clean = if pan.is_finite() {
        pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = (clean.abs() * 100.0).round() as i32;
    if pct <= 2 {
        format!("{COPY_LABEL_PAN} {COPY_LABEL_PAN_CENTER}")
    } else if clean < 0.0 {
        format!("{COPY_LABEL_PAN} 左 {pct}%")
    } else {
        format!("{COPY_LABEL_PAN} 右 {pct}%")
    }
}

#[must_use]
pub fn format_freq_hz_zh(label: &str, hz: f32) -> String {
    let clean = if hz.is_finite() {
        hz.clamp(20.0, 20000.0)
    } else {
        20.0
    };
    if clean >= 1000.0 {
        format!("{label} {:.1} 千赫", clean / 1000.0)
    } else {
        format!("{label} {:.0} 赫兹", clean)
    }
}

#[must_use]
pub fn format_resonance_q_zh(q: f32) -> String {
    let clean = if q.is_finite() {
        q.clamp(0.5, 12.0)
    } else {
        0.7
    };
    format!("{COPY_LABEL_RESONANCE} {clean:.2}")
}

#[must_use]
pub fn format_diffusion_pct_zh(amount: f32) -> String {
    let clean = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (clean * 100.0).round() as i32;
    format!("{COPY_LABEL_DIFFUSION} {pct}%")
}

#[must_use]
pub fn format_correlation_zh(corr: f32) -> String {
    let clean = if corr.is_finite() {
        corr.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    format!("{COPY_LABEL_CORRELATION} {clean:+.2}")
}

#[must_use]
pub fn format_ducking_db_zh(gr_db: f32) -> String {
    let clean = if gr_db.is_finite() {
        gr_db.clamp(-24.0, 0.0)
    } else {
        0.0
    };
    format!("{COPY_LABEL_DUCKING} {clean:.1} 分贝")
}
