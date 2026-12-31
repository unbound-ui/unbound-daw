use super::{AdsrStage, HudViewMode, LfoPolarity, LfoSyncMode, LfoWaveform};

pub const COPY_ACC_ROOT: &str = "低频振荡器与包络曲线悬浮监测面板";
pub const COPY_ACC_CANVAS: &str = "低频振荡波形预览、四段包络曲线与调制控制画布";
pub const COPY_PANEL_TITLE: &str = "调制波形与包络曲线";
pub const COPY_PANEL_SUBTITLE: &str = "实时观测低频振荡相位、极性与起音衰减延音释音形态";

pub const COPY_MODE_SPLIT: &str = "双图并显";
pub const COPY_MODE_LFO_ONLY: &str = "仅振荡波";
pub const COPY_MODE_ENV_ONLY: &str = "仅包络线";

pub const COPY_SECTION_LFO: &str = "低频振荡波形预览";
pub const COPY_SECTION_ENV: &str = "包络曲线预览";
pub const COPY_SECTION_CONTROLS: &str = "快捷调制控制";

pub const COPY_WAVE_SINE: &str = "正弦波";
pub const COPY_WAVE_TRIANGLE: &str = "三角波";
pub const COPY_WAVE_SAW_UP: &str = "上锯齿";
pub const COPY_WAVE_SAW_DOWN: &str = "下锯齿";
pub const COPY_WAVE_SQUARE: &str = "方波";
pub const COPY_WAVE_SAMPLE_HOLD: &str = "采样保持";

pub const COPY_POLARITY_BIPOLAR: &str = "双极性";
pub const COPY_POLARITY_UNIPOLAR: &str = "单极性";

pub const COPY_SYNC_FREE: &str = "自由频率";
pub const COPY_SYNC_TEMPO: &str = "速度同步";

pub const COPY_STAGE_IDLE: &str = "待机";
pub const COPY_STAGE_ATTACK: &str = "起音";
pub const COPY_STAGE_DECAY: &str = "衰减";
pub const COPY_STAGE_SUSTAIN: &str = "延音";
pub const COPY_STAGE_RELEASE: &str = "释音";

pub const COPY_LABEL_RATE: &str = "振荡速率";
pub const COPY_LABEL_PHASE: &str = "起始相位";
pub const COPY_LABEL_DEPTH: &str = "调制深度";
pub const COPY_LABEL_POLARITY: &str = "输出极性";
pub const COPY_LABEL_SYNC: &str = "时钟模式";
pub const COPY_LABEL_CURVE: &str = "曲线张力";
pub const COPY_LABEL_TOTAL_TIME: &str = "包络总时长";
pub const COPY_LABEL_PLAYHEAD: &str = "当前相位";

pub const COPY_AXIS_POS: &str = "正满幅";
pub const COPY_AXIS_ZERO: &str = "零电平";
pub const COPY_AXIS_NEG: &str = "负满幅";
pub const COPY_AXIS_UNIT_ZERO: &str = "最低";
pub const COPY_AXIS_UNIT_FULL: &str = "最高";

pub const COPY_BTN_POLARITY_TOGGLE: &str = "切换极性";
pub const COPY_BTN_SYNC_TOGGLE: &str = "切换同步";
pub const COPY_BTN_STAGE_CYCLE: &str = "切换包络段";
pub const COPY_BTN_DEPTH_DOWN: &str = "减小深度";
pub const COPY_BTN_DEPTH_UP: &str = "增大深度";
pub const COPY_BTN_THEME_NEXT: &str = "切换主题";
pub const COPY_BTN_RESET: &str = "重置参数";

pub const COPY_STATUS_READY: &str = "监测就绪，可点击波形与按钮实时调整调制形态";
pub const COPY_STATUS_SYNCED: &str = "已锁定宿主节拍同步，相位随播放游标推进";
pub const COPY_STATUS_FREE: &str = "当前为自由频率模式，适合非周期颤音与纹理调制";

pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_MS: &str = "毫秒";
pub const COPY_UNIT_PERCENT: &str = "百分比";
pub const COPY_UNIT_DEGREE: &str = "度";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_MODE_SPLIT,
    COPY_MODE_LFO_ONLY,
    COPY_MODE_ENV_ONLY,
    COPY_SECTION_LFO,
    COPY_SECTION_ENV,
    COPY_SECTION_CONTROLS,
    COPY_WAVE_SINE,
    COPY_WAVE_TRIANGLE,
    COPY_WAVE_SAW_UP,
    COPY_WAVE_SAW_DOWN,
    COPY_WAVE_SQUARE,
    COPY_WAVE_SAMPLE_HOLD,
    COPY_POLARITY_BIPOLAR,
    COPY_POLARITY_UNIPOLAR,
    COPY_SYNC_FREE,
    COPY_SYNC_TEMPO,
    COPY_STAGE_IDLE,
    COPY_STAGE_ATTACK,
    COPY_STAGE_DECAY,
    COPY_STAGE_SUSTAIN,
    COPY_STAGE_RELEASE,
    COPY_LABEL_RATE,
    COPY_LABEL_PHASE,
    COPY_LABEL_DEPTH,
    COPY_LABEL_POLARITY,
    COPY_LABEL_SYNC,
    COPY_LABEL_CURVE,
    COPY_LABEL_TOTAL_TIME,
    COPY_LABEL_PLAYHEAD,
    COPY_AXIS_POS,
    COPY_AXIS_ZERO,
    COPY_AXIS_NEG,
    COPY_AXIS_UNIT_ZERO,
    COPY_AXIS_UNIT_FULL,
    COPY_BTN_POLARITY_TOGGLE,
    COPY_BTN_SYNC_TOGGLE,
    COPY_BTN_STAGE_CYCLE,
    COPY_BTN_DEPTH_DOWN,
    COPY_BTN_DEPTH_UP,
    COPY_BTN_THEME_NEXT,
    COPY_BTN_RESET,
    COPY_STATUS_READY,
    COPY_STATUS_SYNCED,
    COPY_STATUS_FREE,
    COPY_UNIT_HZ,
    COPY_UNIT_MS,
    COPY_UNIT_PERCENT,
    COPY_UNIT_DEGREE,
];

#[must_use]
pub const fn view_mode_label(mode: HudViewMode) -> &'static str {
    match mode {
        HudViewMode::Split => COPY_MODE_SPLIT,
        HudViewMode::LfoOnly => COPY_MODE_LFO_ONLY,
        HudViewMode::EnvelopeOnly => COPY_MODE_ENV_ONLY,
    }
}

#[must_use]
pub const fn waveform_label(waveform: LfoWaveform) -> &'static str {
    match waveform {
        LfoWaveform::Sine => COPY_WAVE_SINE,
        LfoWaveform::Triangle => COPY_WAVE_TRIANGLE,
        LfoWaveform::SawUp => COPY_WAVE_SAW_UP,
        LfoWaveform::SawDown => COPY_WAVE_SAW_DOWN,
        LfoWaveform::Square => COPY_WAVE_SQUARE,
        LfoWaveform::SampleAndHold => COPY_WAVE_SAMPLE_HOLD,
    }
}

#[must_use]
pub const fn polarity_label(polarity: LfoPolarity) -> &'static str {
    match polarity {
        LfoPolarity::Bipolar => COPY_POLARITY_BIPOLAR,
        LfoPolarity::Unipolar => COPY_POLARITY_UNIPOLAR,
    }
}

#[must_use]
pub const fn sync_mode_label(sync: LfoSyncMode) -> &'static str {
    match sync {
        LfoSyncMode::FreeHz => COPY_SYNC_FREE,
        LfoSyncMode::TempoSync => COPY_SYNC_TEMPO,
    }
}

#[must_use]
pub const fn adsr_stage_label(stage: AdsrStage) -> &'static str {
    match stage {
        AdsrStage::Idle => COPY_STAGE_IDLE,
        AdsrStage::Attack => COPY_STAGE_ATTACK,
        AdsrStage::Decay => COPY_STAGE_DECAY,
        AdsrStage::Sustain => COPY_STAGE_SUSTAIN,
        AdsrStage::Release => COPY_STAGE_RELEASE,
    }
}

#[must_use]
pub fn format_rate_hz(rate_hz: f32) -> String {
    let safe = if rate_hz.is_finite() {
        rate_hz.clamp(0.01, 40.0)
    } else {
        1.0
    };
    format!("{safe:.2} {COPY_UNIT_HZ}")
}

#[must_use]
pub fn format_phase_deg(phase_norm: f32) -> String {
    let safe = if phase_norm.is_finite() {
        phase_norm.rem_euclid(1.0)
    } else {
        0.0
    };
    let deg = safe * 360.0;
    format!("{deg:.0} {COPY_UNIT_DEGREE}")
}

#[must_use]
pub fn format_depth_percent(depth: f32) -> String {
    let safe = if depth.is_finite() {
        depth.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let pct = safe * 100.0;
    format!("{pct:+.0} {COPY_UNIT_PERCENT}")
}

#[must_use]
pub fn format_duration_ms(ms: f32) -> String {
    let safe = if ms.is_finite() {
        ms.clamp(0.0, 20_000.0)
    } else {
        0.0
    };
    format!("{safe:.0} {COPY_UNIT_MS}")
}

#[must_use]
pub fn format_sustain_percent(level: f32) -> String {
    let safe = if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = safe * 100.0;
    format!("{pct:.0} {COPY_UNIT_PERCENT}")
}

#[must_use]
pub fn format_curvature(curvature: f32) -> String {
    let safe = if curvature.is_finite() {
        curvature.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    format!("{safe:+.2}")
}
