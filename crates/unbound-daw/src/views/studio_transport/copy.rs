pub const COPY_PLAY: &str = "播放";
pub const COPY_PAUSE: &str = "暂停";
pub const COPY_STOP: &str = "停止";
pub const COPY_RECORD: &str = "录制";
pub const COPY_RECORD_ACTIVE: &str = "录制中";
pub const COPY_LOOP: &str = "循环";
pub const COPY_UNDO: &str = "撤销";
pub const COPY_REDO: &str = "重做";
pub const COPY_BPM_DOWN: &str = "-1";
pub const COPY_BPM_UP: &str = "+1";
pub const COPY_TAP_TEMPO: &str = "点拍测速";
pub const COPY_TAP_SHORT: &str = "点拍";
pub const COPY_TAP_COMMIT: &str = "应用速度";
pub const COPY_TAP_RESET: &str = "重置";
pub const COPY_METRONOME: &str = "节拍器";
pub const COPY_METRONOME_SHORT: &str = "节拍";
pub const COPY_COUNT_IN_OFF: &str = "预备拍 关";
pub const COPY_COUNT_IN_ONE: &str = "预备拍 1小节";
pub const COPY_COUNT_IN_TWO: &str = "预备拍 2小节";
pub const COPY_COUNT_IN_SHORT_OFF: &str = "无预备";
pub const COPY_COUNT_IN_SHORT_ONE: &str = "1小节";
pub const COPY_COUNT_IN_SHORT_TWO: &str = "2小节";
pub const COPY_METRONOME_VOLUME: &str = "音量";
pub const COPY_TIMEBASE_MUSICAL: &str = "小节时基";
pub const COPY_TIMEBASE_PHYSICAL: &str = "时间时基";
pub const COPY_TIMEBASE_SWITCH: &str = "切换时基";
pub const COPY_ENGINE_READY: &str = "音频就绪";
pub const COPY_ENGINE_OFFLINE: &str = "离线模式";
pub const COPY_LOAD_NORMAL: &str = "负载平稳";
pub const COPY_LOAD_WARNING: &str = "负载偏高";
pub const COPY_LOAD_CRITICAL: &str = "负载告警";
pub const COPY_COMMAND_PALETTE: &str = "命令面板";
pub const COPY_PERF_DETAIL: &str = "性能详情";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_STATUS_READY: &str = "工作室走带已就绪";
pub const COPY_STATUS_RECORDING: &str = "正在录制工程音轨";
pub const COPY_STATUS_PLAYING: &str = "正在播放当前工程";
pub const COPY_STATUS_STOPPED: &str = "已停止播放";
pub const COPY_STATUS_TIMEBASE_MUSICAL: &str = "已切换为小节拍子主显示";
pub const COPY_STATUS_TIMEBASE_PHYSICAL: &str = "已切换为分秒毫秒主显示";
pub const COPY_STATUS_TAP_SAMPLING: &str = "点拍采集中，请继续按节拍点击";
pub const COPY_STATUS_TAP_APPLIED: &str = "已根据点拍结果更新工程速度";
pub const COPY_STATUS_TAP_RESET: &str = "已重置点拍测速采样";
pub const COPY_STATUS_COMMAND_PALETTE: &str = "已请求打开命令面板";
pub const COPY_STATUS_PERF_DETAIL: &str = "已请求打开性能详情面板";
pub const COPY_ACC_TRANSPORT_BAR: &str = "专业走带顶栏";
pub const COPY_ACC_LCD_CANVAS: &str = "双时基位置与速度显示屏";
pub const COPY_ACC_METRONOME_LED: &str = "节拍器强弱拍指示灯";
pub const COPY_ACC_METRONOME_VOLUME: &str = "节拍器音量滑块";
pub const COPY_ACC_STATUS_BAR: &str = "工作室状态栏";
pub const COPY_ACC_LOAD_BAR: &str = "音频引擎负载指示条";
pub const COPY_ACC_BPM_DOWN: &str = "降低工程速度";
pub const COPY_ACC_BPM_UP: &str = "提高工程速度";
pub const COPY_ACC_TOGGLE_TIMEBASE: &str = "切换主显示时基";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PLAY,
    COPY_PAUSE,
    COPY_STOP,
    COPY_RECORD,
    COPY_RECORD_ACTIVE,
    COPY_LOOP,
    COPY_UNDO,
    COPY_REDO,
    COPY_TAP_TEMPO,
    COPY_TAP_SHORT,
    COPY_TAP_COMMIT,
    COPY_TAP_RESET,
    COPY_METRONOME,
    COPY_METRONOME_SHORT,
    COPY_COUNT_IN_OFF,
    COPY_COUNT_IN_ONE,
    COPY_COUNT_IN_TWO,
    COPY_COUNT_IN_SHORT_OFF,
    COPY_COUNT_IN_SHORT_ONE,
    COPY_COUNT_IN_SHORT_TWO,
    COPY_METRONOME_VOLUME,
    COPY_TIMEBASE_MUSICAL,
    COPY_TIMEBASE_PHYSICAL,
    COPY_TIMEBASE_SWITCH,
    COPY_ENGINE_READY,
    COPY_ENGINE_OFFLINE,
    COPY_LOAD_NORMAL,
    COPY_LOAD_WARNING,
    COPY_LOAD_CRITICAL,
    COPY_COMMAND_PALETTE,
    COPY_PERF_DETAIL,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_STATUS_RECORDING,
    COPY_STATUS_PLAYING,
    COPY_STATUS_STOPPED,
    COPY_STATUS_TIMEBASE_MUSICAL,
    COPY_STATUS_TIMEBASE_PHYSICAL,
    COPY_STATUS_TAP_SAMPLING,
    COPY_STATUS_TAP_APPLIED,
    COPY_STATUS_TAP_RESET,
    COPY_STATUS_COMMAND_PALETTE,
    COPY_STATUS_PERF_DETAIL,
    COPY_ACC_TRANSPORT_BAR,
    COPY_ACC_LCD_CANVAS,
    COPY_ACC_METRONOME_LED,
    COPY_ACC_METRONOME_VOLUME,
    COPY_ACC_STATUS_BAR,
    COPY_ACC_LOAD_BAR,
    COPY_ACC_BPM_DOWN,
    COPY_ACC_BPM_UP,
    COPY_ACC_TOGGLE_TIMEBASE,
];

pub fn format_bpm(bpm_milli: u32) -> String {
    let whole = bpm_milli / 1_000;
    let tenths = (bpm_milli % 1_000) / 100;
    format!("{whole}.{tenths} BPM")
}

pub fn format_time_signature(numerator: u8, denominator: u8) -> String {
    format!("{numerator}/{denominator}")
}

pub fn format_sample_rate_and_buffer(sample_rate_hz: u32, buffer_frames: u32) -> String {
    format!("{sample_rate_hz} Hz · {buffer_frames} 采样")
}

pub fn format_load_and_underrun(load_percent: f32, underrun_count: u32) -> String {
    let clamped = load_percent.clamp(0.0, 100.0);
    if underrun_count == 0 {
        format!("负载 {clamped:.0}% · 无欠载")
    } else {
        format!("负载 {clamped:.0}% · 欠载 {underrun_count} 次")
    }
}

pub fn format_voices_and_history(
    active_voices: u32,
    max_voices: u32,
    history_depth: usize,
    max_history_depth: usize,
) -> String {
    format!("声部 {active_voices}/{max_voices} · 历史 {history_depth}/{max_history_depth}")
}

pub fn format_metronome_volume_percent(volume: f32) -> String {
    let pct = (volume.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("{COPY_METRONOME_VOLUME} {pct}%")
}

pub fn format_tap_candidate(bpm_milli: u32, tap_count: usize) -> String {
    format!("采样 {tap_count} 次 · {}", format_bpm(bpm_milli))
}
