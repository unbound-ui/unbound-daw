pub const COPY_BTN_PLAY: &str = "播放";
pub const COPY_BTN_PAUSE: &str = "暂停";
pub const COPY_BTN_STOP: &str = "停止";
pub const COPY_BTN_RETURN_ZERO: &str = "起点";
pub const COPY_BTN_LOOP: &str = "循环";
pub const COPY_BTN_RECORD: &str = "录制";

pub const COPY_ACC_TRANSPORT_BAR: &str = "专业走带控制顶栏";
pub const COPY_ACC_LCD_PANEL: &str = "双时基位置读数面板";
pub const COPY_ACC_PLAY: &str = "播放或暂停走带";
pub const COPY_ACC_STOP: &str = "停止走带并归位";
pub const COPY_ACC_RETURN_ZERO: &str = "返回工程起点";
pub const COPY_ACC_LOOP: &str = "切换区间循环播放";
pub const COPY_ACC_RECORD: &str = "切换录制待命状态";
pub const COPY_ACC_TOGGLE_TIMEBASE: &str = "切换音乐时基与物理时间主副显示";

pub const COPY_BTN_TOGGLE_TIMEBASE: &str = "切时基";
pub const COPY_BTN_TOGGLE_TIMEBASE_NARROW: &str = "时基";
pub const COPY_LABEL_MUSICAL_TIMEBASE: &str = "音乐时基";
pub const COPY_LABEL_PHYSICAL_TIMEBASE: &str = "物理时间";
pub const COPY_LABEL_LOOP_RANGE: &str = "循环区间";

pub const COPY_BTN_BPM_DOWN: &str = "-5";
pub const COPY_BTN_BPM_UP: &str = "+5";
pub const COPY_ACC_BPM_DOWN: &str = "降低工程速度";
pub const COPY_ACC_BPM_UP: &str = "提高工程速度";

pub const COPY_BTN_TAP_TEMPO: &str = "点击测速";
pub const COPY_BTN_TAP_TEMPO_NARROW: &str = "测速";
pub const COPY_BTN_TAP_APPLY: &str = "应用";
pub const COPY_BTN_TAP_RESET: &str = "重置";
pub const COPY_ACC_TAP_TEMPO: &str = "按节拍连续点击以测算速度";
pub const COPY_ACC_TAP_APPLY: &str = "将测速候选速度写入工程";
pub const COPY_ACC_TAP_RESET: &str = "重置当前点击测速窗口";
pub const COPY_TAP_WAITING: &str = "等待节拍";

pub const COPY_BTN_METRONOME: &str = "节拍器";
pub const COPY_BTN_METRONOME_NARROW: &str = "节拍";
pub const COPY_ACC_METRONOME: &str = "开关节拍器提示音";
pub const COPY_ACC_METRONOME_LEDS: &str = "节拍器强拍与弱拍指示灯";
pub const COPY_COUNT_IN_OFF: &str = "预备拍：关";
pub const COPY_COUNT_IN_ONE: &str = "预备拍：1 小节";
pub const COPY_COUNT_IN_TWO: &str = "预备拍：2 小节";
pub const COPY_COUNT_IN_OFF_NARROW: &str = "预备关";
pub const COPY_COUNT_IN_ONE_NARROW: &str = "预备1节";
pub const COPY_COUNT_IN_TWO_NARROW: &str = "预备2节";
pub const COPY_ACC_COUNT_IN: &str = "切换录音预备拍小节数";
pub const COPY_METRONOME_VOL_LABEL: &str = "节拍音量";
pub const COPY_ACC_METRONOME_VOL_DOWN: &str = "降低节拍器音量";
pub const COPY_ACC_METRONOME_VOL_UP: &str = "提高节拍器音量";
pub const COPY_ACC_METRONOME_VOL_SLIDER: &str = "调节节拍器输出音量";
pub const COPY_BEAT_DOWNBEAT: &str = "强拍";
pub const COPY_BEAT_SUBBEAT: &str = "弱拍";

pub const COPY_ACC_STATUS_BAR: &str = "工作室音频状态栏";
pub const COPY_AUDIO_READY: &str = "硬件就绪";
pub const COPY_AUDIO_OFFLINE: &str = "离线回退";
pub const COPY_AUDIO_READY_NARROW: &str = "就绪";
pub const COPY_AUDIO_OFFLINE_NARROW: &str = "离线";
pub const COPY_LOAD_TIER_NORMAL: &str = "平稳";
pub const COPY_LOAD_TIER_WARNING: &str = "偏高";
pub const COPY_LOAD_TIER_CRITICAL: &str = "过载";
pub const COPY_ACC_LOAD_CAPSULE: &str = "实时音频处理负载与欠载告警指示";
pub const COPY_BTN_COMMAND_PALETTE: &str = "命令面板";
pub const COPY_BTN_COMMAND_PALETTE_NARROW: &str = "命令";
pub const COPY_ACC_COMMAND_PALETTE: &str = "打开快捷命令面板";
pub const COPY_BTN_PERF_DETAILS: &str = "性能详情";
pub const COPY_BTN_PERF_DETAILS_NARROW: &str = "性能";
pub const COPY_ACC_PERF_DETAILS: &str = "打开实时性能监视详情";
pub const COPY_STATUS_READY_NOTICE: &str = "工作室就绪";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_BTN_PLAY,
    COPY_BTN_PAUSE,
    COPY_BTN_STOP,
    COPY_BTN_RETURN_ZERO,
    COPY_BTN_LOOP,
    COPY_BTN_RECORD,
    COPY_ACC_TRANSPORT_BAR,
    COPY_ACC_LCD_PANEL,
    COPY_ACC_PLAY,
    COPY_ACC_STOP,
    COPY_ACC_RETURN_ZERO,
    COPY_ACC_LOOP,
    COPY_ACC_RECORD,
    COPY_ACC_TOGGLE_TIMEBASE,
    COPY_BTN_TOGGLE_TIMEBASE,
    COPY_BTN_TOGGLE_TIMEBASE_NARROW,
    COPY_LABEL_MUSICAL_TIMEBASE,
    COPY_LABEL_PHYSICAL_TIMEBASE,
    COPY_LABEL_LOOP_RANGE,
    COPY_BTN_BPM_DOWN,
    COPY_BTN_BPM_UP,
    COPY_ACC_BPM_DOWN,
    COPY_ACC_BPM_UP,
    COPY_BTN_TAP_TEMPO,
    COPY_BTN_TAP_TEMPO_NARROW,
    COPY_BTN_TAP_APPLY,
    COPY_BTN_TAP_RESET,
    COPY_ACC_TAP_TEMPO,
    COPY_ACC_TAP_APPLY,
    COPY_ACC_TAP_RESET,
    COPY_TAP_WAITING,
    COPY_BTN_METRONOME,
    COPY_BTN_METRONOME_NARROW,
    COPY_ACC_METRONOME,
    COPY_ACC_METRONOME_LEDS,
    COPY_COUNT_IN_OFF,
    COPY_COUNT_IN_ONE,
    COPY_COUNT_IN_TWO,
    COPY_COUNT_IN_OFF_NARROW,
    COPY_COUNT_IN_ONE_NARROW,
    COPY_COUNT_IN_TWO_NARROW,
    COPY_ACC_COUNT_IN,
    COPY_METRONOME_VOL_LABEL,
    COPY_ACC_METRONOME_VOL_DOWN,
    COPY_ACC_METRONOME_VOL_UP,
    COPY_ACC_METRONOME_VOL_SLIDER,
    COPY_BEAT_DOWNBEAT,
    COPY_BEAT_SUBBEAT,
    COPY_ACC_STATUS_BAR,
    COPY_AUDIO_READY,
    COPY_AUDIO_OFFLINE,
    COPY_AUDIO_READY_NARROW,
    COPY_AUDIO_OFFLINE_NARROW,
    COPY_LOAD_TIER_NORMAL,
    COPY_LOAD_TIER_WARNING,
    COPY_LOAD_TIER_CRITICAL,
    COPY_ACC_LOAD_CAPSULE,
    COPY_BTN_COMMAND_PALETTE,
    COPY_BTN_COMMAND_PALETTE_NARROW,
    COPY_ACC_COMMAND_PALETTE,
    COPY_BTN_PERF_DETAILS,
    COPY_BTN_PERF_DETAILS_NARROW,
    COPY_ACC_PERF_DETAILS,
    COPY_STATUS_READY_NOTICE,
];

pub fn format_bpm_readout(bpm_milli: u32) -> String {
    let whole = bpm_milli / 1_000;
    let tenths = (bpm_milli % 1_000) / 100;
    format!("{whole}.{tenths} BPM")
}

pub fn format_tap_candidate_badge(bpm_milli: u32, tap_count: usize, narrow: bool) -> String {
    let whole = bpm_milli / 1_000;
    let tenths = (bpm_milli % 1_000) / 100;
    if narrow {
        format!("{whole}.{tenths}")
    } else {
        format!("候选 {whole}.{tenths} BPM（{tap_count}次）")
    }
}

pub fn format_metronome_volume(volume_percent: u8) -> String {
    format!("{volume_percent}%")
}

pub fn format_audio_mode_capsule(ready: bool, device_name: &str, narrow: bool) -> String {
    let mode = match (ready, narrow) {
        (true, false) => COPY_AUDIO_READY,
        (true, true) => COPY_AUDIO_READY_NARROW,
        (false, false) => COPY_AUDIO_OFFLINE,
        (false, true) => COPY_AUDIO_OFFLINE_NARROW,
    };
    let trimmed = device_name.trim();
    if narrow || trimmed.is_empty() {
        mode.to_string()
    } else {
        let mut short = String::new();
        for (idx, ch) in trimmed.chars().enumerate() {
            if idx >= 14 {
                short.push('…');
                break;
            }
            short.push(ch);
        }
        format!("{short} · {mode}")
    }
}

pub fn format_sample_rate_buffer_capsule(
    sample_rate_hz: u32,
    buffer_frames: u32,
    narrow: bool,
) -> String {
    let sr_label = if sample_rate_hz.is_multiple_of(1_000) {
        format!("{} kHz", sample_rate_hz / 1_000)
    } else {
        format!("{:.1} kHz", f64::from(sample_rate_hz) / 1_000.0)
    };
    if narrow {
        format!("{sr_label}·{buffer_frames}帧")
    } else {
        format!("{sr_label} · {buffer_frames} 帧")
    }
}

pub fn format_load_xrun_capsule(
    cpu_load_percent: f32,
    xrun_count: u64,
    tier_label: &str,
    narrow: bool,
) -> String {
    let load = if cpu_load_percent.is_finite() && cpu_load_percent >= 0.0 {
        cpu_load_percent.min(999.0)
    } else {
        0.0
    };
    if narrow {
        if xrun_count > 0 {
            format!("负载{load:.0}%·欠载{xrun_count}")
        } else {
            format!("负载{load:.0}%·{tier_label}")
        }
    } else if xrun_count > 0 {
        format!("负载 {load:.0}% · 欠载 {xrun_count}")
    } else {
        format!("负载 {load:.0}% · {tier_label}")
    }
}

pub fn format_voices_history_capsule(
    active_voices: u32,
    undo_depth: usize,
    redo_depth: usize,
    narrow: bool,
) -> String {
    if narrow {
        format!("{active_voices}声·撤{undo_depth}/重{redo_depth}")
    } else {
        format!("{active_voices} 声部 · 撤销 {undo_depth} / 重做 {redo_depth}")
    }
}
