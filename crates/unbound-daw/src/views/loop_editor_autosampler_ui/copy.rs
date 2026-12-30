pub const COPY_PANEL_TITLE: &str = "循环接缝与自动采样工作台";
pub const COPY_PANEL_SUBTITLE: &str = "双倍放大零交叉叠加 · 自动采样向导 · 包络与滤波宏控";

pub const COPY_SECTION_OVERVIEW: &str = "采样全览与循环区间";
pub const COPY_SECTION_SEAM_ZOOM: &str = "零交叉循环接缝 · 双倍放大叠加";
pub const COPY_SECTION_WIZARD: &str = "自动采样向导";
pub const COPY_SECTION_MACRO: &str = "包络与滤波宏控";

pub const COPY_LEGEND_PRE_SEAM: &str = "接缝前尾部";
pub const COPY_LEGEND_POST_SEAM: &str = "接缝后头部";
pub const COPY_LEGEND_BLENDED: &str = "等功率混合";

pub const COPY_LABEL_LOOP_START: &str = "起点";
pub const COPY_LABEL_LOOP_END: &str = "终点";
pub const COPY_LABEL_CROSSFADE: &str = "交叉淡变";
pub const COPY_LABEL_SEAM_CORR: &str = "相位匹配";
pub const COPY_LABEL_SEAM_DELTA: &str = "接缝跳变";
pub const COPY_LABEL_DETECTED_PITCH: &str = "定音结果";

pub const COPY_BTN_AUTO_BEST_LOOP: &str = "自动搜寻最佳循环";
pub const COPY_BTN_YIN_AUTO_TUNE: &str = "自动定音校准";
pub const COPY_BTN_START_CAPTURE: &str = "开始自动采样";
pub const COPY_BTN_CANCEL_CAPTURE: &str = "取消采样";
pub const COPY_BTN_EXPORT_SFZ: &str = "导出标准音色";
pub const COPY_BTN_LEGATO_GLIDE: &str = "连奏滑音";

pub const COPY_PHASE_CONFIGURING: &str = "参数配置中";
pub const COPY_PHASE_CAPTURING: &str = "正在自动采样";
pub const COPY_PHASE_TRIMMING: &str = "自动裁剪与定音";
pub const COPY_PHASE_COMPLETED: &str = "采样已完成";
pub const COPY_PHASE_CANCELLED: &str = "采样已取消";

pub const COPY_PARAM_KEY_RANGE: &str = "采样音域";
pub const COPY_PARAM_PITCH_STEP: &str = "音高步长";
pub const COPY_PARAM_VEL_LAYERS: &str = "力度分层";
pub const COPY_PARAM_ROUND_ROBIN: &str = "轮循次数";
pub const COPY_PARAM_SUSTAIN_TAIL: &str = "延音与尾音";
pub const COPY_PARAM_SILENCE_TRIM: &str = "静音裁剪";

pub const COPY_FILTER_SECTION: &str = "多模滤波器";
pub const COPY_FILTER_LOWPASS: &str = "低通";
pub const COPY_FILTER_HIGHPASS: &str = "高通";
pub const COPY_FILTER_BANDPASS: &str = "带通";
pub const COPY_FILTER_NOTCH: &str = "陷波";
pub const COPY_FILTER_BYPASS: &str = "旁通";

pub const COPY_ENV_SECTION: &str = "五段包络曲线";
pub const COPY_MACRO_ATTACK: &str = "起音";
pub const COPY_MACRO_HOLD: &str = "保持";
pub const COPY_MACRO_DECAY: &str = "衰减";
pub const COPY_MACRO_SUSTAIN: &str = "延音";
pub const COPY_MACRO_RELEASE: &str = "释放";
pub const COPY_MACRO_CUTOFF: &str = "截止频率";
pub const COPY_MACRO_RESONANCE: &str = "共振峰";
pub const COPY_MACRO_GLIDE: &str = "滑音时长";

pub const COPY_LEGATO_ON: &str = "连奏滑音已开";
pub const COPY_LEGATO_OFF: &str = "连奏滑音已关";

pub const COPY_STATUS_EXPORT_READY: &str = "已就绪，可一键导出多采样标准音色包";
pub const COPY_STATUS_DEFAULT_ZONE: &str = "大钢琴中央音区 · 力度三层";
pub const COPY_STATUS_DEFAULT_JOB: &str = "正在录制中央音区高力度采样并自动校准零交叉";

pub const COPY_ACC_ROOT: &str = "循环接缝编辑器、自动采样向导与包络滤波宏控工作台";
pub const COPY_ACC_HEADER: &str = "工作台标题与快捷操作栏";
pub const COPY_ACC_CANVAS: &str = "双倍放大循环接缝波形、自动采样进度与包络滤波可视化画布";
pub const COPY_ACC_FOOTER: &str = "采样任务状态与标准音色导出操作栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_OVERVIEW,
    COPY_SECTION_SEAM_ZOOM,
    COPY_SECTION_WIZARD,
    COPY_SECTION_MACRO,
    COPY_LEGEND_PRE_SEAM,
    COPY_LEGEND_POST_SEAM,
    COPY_LEGEND_BLENDED,
    COPY_LABEL_LOOP_START,
    COPY_LABEL_LOOP_END,
    COPY_LABEL_CROSSFADE,
    COPY_LABEL_SEAM_CORR,
    COPY_LABEL_SEAM_DELTA,
    COPY_LABEL_DETECTED_PITCH,
    COPY_BTN_AUTO_BEST_LOOP,
    COPY_BTN_YIN_AUTO_TUNE,
    COPY_BTN_START_CAPTURE,
    COPY_BTN_CANCEL_CAPTURE,
    COPY_BTN_EXPORT_SFZ,
    COPY_BTN_LEGATO_GLIDE,
    COPY_PHASE_CONFIGURING,
    COPY_PHASE_CAPTURING,
    COPY_PHASE_TRIMMING,
    COPY_PHASE_COMPLETED,
    COPY_PHASE_CANCELLED,
    COPY_PARAM_KEY_RANGE,
    COPY_PARAM_PITCH_STEP,
    COPY_PARAM_VEL_LAYERS,
    COPY_PARAM_ROUND_ROBIN,
    COPY_PARAM_SUSTAIN_TAIL,
    COPY_PARAM_SILENCE_TRIM,
    COPY_FILTER_SECTION,
    COPY_FILTER_LOWPASS,
    COPY_FILTER_HIGHPASS,
    COPY_FILTER_BANDPASS,
    COPY_FILTER_NOTCH,
    COPY_FILTER_BYPASS,
    COPY_ENV_SECTION,
    COPY_MACRO_ATTACK,
    COPY_MACRO_HOLD,
    COPY_MACRO_DECAY,
    COPY_MACRO_SUSTAIN,
    COPY_MACRO_RELEASE,
    COPY_MACRO_CUTOFF,
    COPY_MACRO_RESONANCE,
    COPY_MACRO_GLIDE,
    COPY_LEGATO_ON,
    COPY_LEGATO_OFF,
    COPY_STATUS_EXPORT_READY,
    COPY_STATUS_DEFAULT_ZONE,
    COPY_STATUS_DEFAULT_JOB,
    COPY_ACC_ROOT,
    COPY_ACC_HEADER,
    COPY_ACC_CANVAS,
    COPY_ACC_FOOTER,
];

#[must_use]
pub fn filter_mode_label(mode_index: u8) -> &'static str {
    match mode_index {
        0 => COPY_FILTER_LOWPASS,
        1 => COPY_FILTER_HIGHPASS,
        2 => COPY_FILTER_BANDPASS,
        3 => COPY_FILTER_NOTCH,
        _ => COPY_FILTER_BYPASS,
    }
}

#[must_use]
pub fn format_crossfade_ms(crossfade_ms: f32) -> String {
    let clamped = if crossfade_ms.is_finite() {
        crossfade_ms.clamp(0.0, 500.0)
    } else {
        0.0
    };
    format!("{COPY_LABEL_CROSSFADE} {clamped:.1} 毫秒")
}

#[must_use]
pub fn format_seam_correlation(corr: f32) -> String {
    let pct = if corr.is_finite() {
        (corr.clamp(-1.0, 1.0) * 100.0).round()
    } else {
        0.0
    };
    format!("{COPY_LABEL_SEAM_CORR} {pct:.0}%")
}

#[must_use]
pub fn format_seam_discontinuity(delta: f32) -> String {
    let val = if delta.is_finite() {
        delta.clamp(0.0, 2.0)
    } else {
        0.0
    };
    format!("{COPY_LABEL_SEAM_DELTA} {val:.3}")
}

#[must_use]
pub fn format_fine_tune_cents(pitch_label: &str, cents: i16) -> String {
    let clamped = cents.clamp(-100, 100);
    if clamped > 0 {
        format!("{pitch_label} (+{clamped} 音分)")
    } else {
        format!("{pitch_label} ({clamped} 音分)")
    }
}

#[must_use]
pub fn format_loop_bounds_pct(start_norm: f32, end_norm: f32) -> String {
    let s = (start_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    let e = (end_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("{COPY_LABEL_LOOP_START} {s}% · {COPY_LABEL_LOOP_END} {e}%")
}

#[must_use]
pub fn format_progress_summary(completed: u16, total: u16) -> String {
    let safe_total = total.max(1);
    let safe_done = completed.min(safe_total);
    let pct = (u32::from(safe_done) * 100) / u32::from(safe_total);
    format!("已完成 {safe_done} / {safe_total} 项 ({pct}%)")
}

#[must_use]
pub fn format_pitch_step(step: u8) -> String {
    let safe = step.max(1);
    format!("每 {safe} 半音")
}

#[must_use]
pub fn format_velocity_layers(layers: u8) -> String {
    let safe = layers.max(1);
    format!("{safe} 力度层")
}

#[must_use]
pub fn format_round_robin(takes: u8) -> String {
    let safe = takes.max(1);
    format!("{safe} 轮交替")
}

#[must_use]
pub fn format_sustain_tail(sustain_ms: u32, tail_ms: u32) -> String {
    format!("{sustain_ms} / {tail_ms} 毫秒")
}

#[must_use]
pub fn format_silence_trim(db: f32) -> String {
    let val = if db.is_finite() {
        db.clamp(-96.0, -6.0)
    } else {
        -60.0
    };
    format!("{val:.0} 分贝")
}

#[must_use]
pub fn format_macro_value_zh(param_index: u8, value_norm: f32) -> String {
    let v = if value_norm.is_finite() {
        value_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match param_index {
        0 => format!("{:.0} 毫秒", 1.0 + v * v * 1499.0),
        1 => format!("{:.0} 毫秒", v * 500.0),
        2 => format!("{:.0} 毫秒", 10.0 + v * v * 2990.0),
        3 => format!("{:.0}%", v * 100.0),
        4 => format!("{:.0} 毫秒", 15.0 + v * v * 3985.0),
        5 => {
            let hz = 40.0 * (500.0_f32).powf(v);
            if hz >= 1000.0 {
                format!("{:.1} 千赫", hz / 1000.0)
            } else {
                format!("{hz:.0} 赫兹")
            }
        }
        6 => format!("{:.0}%", v * 100.0),
        _ => format!("{:.0} 毫秒", v * 600.0),
    }
}
