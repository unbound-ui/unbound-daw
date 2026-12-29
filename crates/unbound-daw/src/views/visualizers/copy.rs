pub const COPY_PANEL_TITLE: &str = "实时声学可视化仪表组";
pub const COPY_PANEL_SUBTITLE: &str = "频谱分析仪、相位相关与声场示波器、广播级母带响度表";

pub const COPY_SECTION_FFT: &str = "实时频谱分析仪";
pub const COPY_SECTION_GONIOMETER: &str = "立体声声场与相位相关";
pub const COPY_SECTION_LUFS: &str = "广播级母带响度表";

pub const COPY_SLOPE_FLAT: &str = "倾斜 0 dB/oct";
pub const COPY_SLOPE_PINK: &str = "倾斜 +3 dB/oct";
pub const COPY_SLOPE_STUDIO: &str = "倾斜 +4.5 dB/oct";

pub const COPY_SMOOTH_FAST: &str = "平滑 极速";
pub const COPY_SMOOTH_MEDIUM: &str = "平滑 均衡";
pub const COPY_SMOOTH_SLOW: &str = "平滑 柔和";

pub const COPY_PEAK_HOLD_ON: &str = "峰值保持 开";
pub const COPY_PEAK_HOLD_OFF: &str = "峰值保持 关";
pub const COPY_PEAK_HOLD_RESET: &str = "清除峰值";

pub const COPY_PERSISTENCE_ON: &str = "余晖轨迹 开";
pub const COPY_PERSISTENCE_OFF: &str = "余晖轨迹 关";

pub const COPY_PHASE_IN_PHASE: &str = "相位良好";
pub const COPY_PHASE_WIDE: &str = "声场偏宽";
pub const COPY_PHASE_ANTI_WARNING: &str = "反相告警";

pub const COPY_TARGET_STREAMING: &str = "流媒体 -14 LUFS";
pub const COPY_TARGET_BROADCAST: &str = "广播标准 -23 LUFS";
pub const COPY_TARGET_RELEASE: &str = "响度发行 -9 LUFS";

pub const COPY_LUFS_RESET: &str = "重置积分与削波";
pub const COPY_CLIP_SAFE: &str = "真峰值安全";
pub const COPY_CLIP_LATCHED: &str = "削波锁定告警";

pub const COPY_LABEL_MOMENTARY: &str = "瞬时响度";
pub const COPY_LABEL_SHORT_TERM: &str = "短期响度";
pub const COPY_LABEL_INTEGRATED: &str = "积分响度";
pub const COPY_LABEL_LRA: &str = "动态范围";
pub const COPY_LABEL_TRUE_PEAK: &str = "真峰值 L/R";
pub const COPY_LABEL_CORRELATION: &str = "相位相关";
pub const COPY_HOVER_IDLE: &str = "移动指针查看频点与音名";

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";

pub const COPY_STATUS_READY: &str = "实时声学监测已就绪";
pub const COPY_STATUS_SLOPE_CHANGED: &str = "已切换频谱倾斜补偿曲线";
pub const COPY_STATUS_SMOOTH_CHANGED: &str = "已切换频谱时间平滑档位";
pub const COPY_STATUS_PEAK_TOGGLED: &str = "已切换峰值保持显示状态";
pub const COPY_STATUS_PEAK_RESET: &str = "已清除频谱峰值保持包络";
pub const COPY_STATUS_PERSISTENCE_TOGGLED: &str = "已切换声场余晖衰减轨迹";
pub const COPY_STATUS_TARGET_CHANGED: &str = "已切换母带目标响度参考线";
pub const COPY_STATUS_LUFS_RESET: &str = "已重置积分响度与真峰值削波锁存";

pub const COPY_ACC_PANEL_ROOT: &str = "实时声学可视化仪表组面板";
pub const COPY_ACC_FFT_CANVAS: &str = "对数频率实时频谱分析画布";
pub const COPY_ACC_GONIOMETER_CANVAS: &str = "立体声利萨如声场示波器与相位相关表";
pub const COPY_ACC_LUFS_CANVAS: &str = "广播级母带响度与真峰值仪表画布";
pub const COPY_ACC_PEAK_RESET_BTN: &str = "一键清除频谱峰值保持包络";
pub const COPY_ACC_LUFS_RESET_BTN: &str = "一键重置积分响度与削波告警锁定";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_SECTION_FFT,
    COPY_SECTION_GONIOMETER,
    COPY_SECTION_LUFS,
    COPY_SLOPE_FLAT,
    COPY_SLOPE_PINK,
    COPY_SLOPE_STUDIO,
    COPY_SMOOTH_FAST,
    COPY_SMOOTH_MEDIUM,
    COPY_SMOOTH_SLOW,
    COPY_PEAK_HOLD_ON,
    COPY_PEAK_HOLD_OFF,
    COPY_PEAK_HOLD_RESET,
    COPY_PERSISTENCE_ON,
    COPY_PERSISTENCE_OFF,
    COPY_PHASE_IN_PHASE,
    COPY_PHASE_WIDE,
    COPY_PHASE_ANTI_WARNING,
    COPY_TARGET_STREAMING,
    COPY_TARGET_BROADCAST,
    COPY_TARGET_RELEASE,
    COPY_LUFS_RESET,
    COPY_CLIP_SAFE,
    COPY_CLIP_LATCHED,
    COPY_LABEL_MOMENTARY,
    COPY_LABEL_SHORT_TERM,
    COPY_LABEL_INTEGRATED,
    COPY_LABEL_LRA,
    COPY_LABEL_TRUE_PEAK,
    COPY_LABEL_CORRELATION,
    COPY_HOVER_IDLE,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_STATUS_SLOPE_CHANGED,
    COPY_STATUS_SMOOTH_CHANGED,
    COPY_STATUS_PEAK_TOGGLED,
    COPY_STATUS_PEAK_RESET,
    COPY_STATUS_PERSISTENCE_TOGGLED,
    COPY_STATUS_TARGET_CHANGED,
    COPY_STATUS_LUFS_RESET,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_FFT_CANVAS,
    COPY_ACC_GONIOMETER_CANVAS,
    COPY_ACC_LUFS_CANVAS,
    COPY_ACC_PEAK_RESET_BTN,
    COPY_ACC_LUFS_RESET_BTN,
];

pub fn format_freq_hz(freq_hz: f32) -> String {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return "0 Hz".to_string();
    }
    if freq_hz >= 1000.0 {
        format!("{:.2} kHz", freq_hz / 1000.0)
    } else {
        format!("{freq_hz:.0} Hz")
    }
}

pub fn format_grid_freq_label(freq_hz: f32) -> String {
    if freq_hz >= 1000.0 {
        let khz = freq_hz / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            format!("{}k", khz.round() as i32)
        } else {
            format!("{khz:.1}k")
        }
    } else {
        format!("{}", freq_hz.round() as i32)
    }
}

pub fn format_db(db: f32) -> String {
    if !db.is_finite() || db <= -90.0 {
        "-∞ dB".to_string()
    } else {
        format!("{db:.1} dB")
    }
}

pub fn format_lufs(lufs: f32) -> String {
    if !lufs.is_finite() || lufs <= -70.0 {
        "-∞ LUFS".to_string()
    } else {
        format!("{lufs:.1} LUFS")
    }
}

pub fn format_lra(lra: f32) -> String {
    if !lra.is_finite() || lra < 0.0 {
        "0.0 LU".to_string()
    } else {
        format!("{lra:.1} LU")
    }
}

pub fn format_true_peak(dbtp: f32) -> String {
    if !dbtp.is_finite() || dbtp <= -90.0 {
        "-∞ dBTP".to_string()
    } else {
        format!("{dbtp:+.1} dBTP")
    }
}

pub fn format_correlation(corr: f32) -> String {
    if !corr.is_finite() {
        "0.00".to_string()
    } else {
        format!("{:+.2}", corr.clamp(-1.0, 1.0))
    }
}

pub fn format_hover_readout(note_name: &str, freq_hz: f32, level_db: f32) -> String {
    format!(
        "{note_name} ({}) · {}",
        format_freq_hz(freq_hz),
        format_db(level_db)
    )
}
