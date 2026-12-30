pub const COPY_PANEL_TITLE: &str = "同步试听台";
pub const COPY_PANEL_SUBTITLE: &str = "波形切片预览 · 宿主速度与调性同步 · 响度匹配";
pub const COPY_EMPTY_SAMPLE_NAME: &str = "未选中音频素材";
pub const COPY_EMPTY_WAVEFORM_HINT: &str = "在素材库中点选音频即可实时试听与拖拽切片区间";

pub const COPY_BTN_PLAY: &str = "播放试听";
pub const COPY_BTN_STOP: &str = "停止试听";
pub const COPY_BTN_AUTO_AUDITION: &str = "自动试听";
pub const COPY_BTN_LOOP: &str = "循环区间";
pub const COPY_BTN_SYNC_BPM: &str = "速度同步";
pub const COPY_BTN_SYNC_KEY: &str = "调性锁止";
pub const COPY_BTN_LOUDNESS_MATCH: &str = "响度匹配";
pub const COPY_BTN_RESET_LOOP: &str = "重置区间";
pub const COPY_BTN_VOL_DOWN: &str = "音量减";
pub const COPY_BTN_VOL_UP: &str = "音量加";

pub const COPY_QUANTIZE_SECTION: &str = "起播量化";
pub const COPY_QUANTIZE_IMMEDIATE: &str = "即时";
pub const COPY_QUANTIZE_HALF_BEAT: &str = "半拍";
pub const COPY_QUANTIZE_ONE_BEAT: &str = "1拍";
pub const COPY_QUANTIZE_ONE_BAR: &str = "1小节";

pub const COPY_SEND_TRACK: &str = "发送到音轨";
pub const COPY_SEND_SAMPLER: &str = "发送到采样器";

pub const COPY_LABEL_VOLUME: &str = "试听音量";
pub const COPY_LABEL_METER: &str = "试听电平";
pub const COPY_LABEL_LOUDNESS_OFF: &str = "响度匹配已关";
pub const COPY_LABEL_WAITING_BAR: &str = "等待小节边界起播";
pub const COPY_LABEL_PLAYING: &str = "正在同步试听";
pub const COPY_LABEL_STANDBY: &str = "待机就绪";
pub const COPY_LABEL_DRAG_ACTIVE: &str = "拖入音轨预览中";
pub const COPY_LABEL_DRAG_DEFAULT_TARGET: &str = "松手即可落入当前选中音频轨道";
pub const COPY_LABEL_LOOP_START_HANDLE: &str = "起点";
pub const COPY_LABEL_LOOP_END_HANDLE: &str = "终点";
pub const COPY_LABEL_LEFT_CH: &str = "左";
pub const COPY_LABEL_RIGHT_CH: &str = "右";

pub const COPY_ACC_ROOT: &str = "底部同步试听台与交互式波形切片预览工作区";
pub const COPY_ACC_WAVEFORM_CANVAS: &str = "交互式波形切片画布与实时播放头预览";
pub const COPY_ACC_CONTROLS_BAR: &str = "试听开关、同步控制、量化模式与发送操作栏";
pub const COPY_ACC_FOOTER_BAR: &str = "当前试听素材状态与切片区间摘要栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_EMPTY_SAMPLE_NAME,
    COPY_EMPTY_WAVEFORM_HINT,
    COPY_BTN_PLAY,
    COPY_BTN_STOP,
    COPY_BTN_AUTO_AUDITION,
    COPY_BTN_LOOP,
    COPY_BTN_SYNC_BPM,
    COPY_BTN_SYNC_KEY,
    COPY_BTN_LOUDNESS_MATCH,
    COPY_BTN_RESET_LOOP,
    COPY_BTN_VOL_DOWN,
    COPY_BTN_VOL_UP,
    COPY_QUANTIZE_SECTION,
    COPY_QUANTIZE_IMMEDIATE,
    COPY_QUANTIZE_HALF_BEAT,
    COPY_QUANTIZE_ONE_BEAT,
    COPY_QUANTIZE_ONE_BAR,
    COPY_SEND_TRACK,
    COPY_SEND_SAMPLER,
    COPY_LABEL_VOLUME,
    COPY_LABEL_METER,
    COPY_LABEL_LOUDNESS_OFF,
    COPY_LABEL_WAITING_BAR,
    COPY_LABEL_PLAYING,
    COPY_LABEL_STANDBY,
    COPY_LABEL_DRAG_ACTIVE,
    COPY_LABEL_DRAG_DEFAULT_TARGET,
    COPY_LABEL_LOOP_START_HANDLE,
    COPY_LABEL_LOOP_END_HANDLE,
    COPY_LABEL_LEFT_CH,
    COPY_LABEL_RIGHT_CH,
    COPY_ACC_ROOT,
    COPY_ACC_WAVEFORM_CANVAS,
    COPY_ACC_CONTROLS_BAR,
    COPY_ACC_FOOTER_BAR,
];

#[must_use]
pub fn format_volume_db(db: f32) -> String {
    if !db.is_finite() || db <= -59.9 {
        "静音".to_string()
    } else if db > 0.05 {
        format!("+{db:.1} 分贝")
    } else {
        format!("{db:.1} 分贝")
    }
}

#[must_use]
pub fn format_loudness_badge(enabled: bool, compensation_db: f32) -> String {
    if !enabled {
        return COPY_LABEL_LOUDNESS_OFF.to_string();
    }
    if !compensation_db.is_finite() || compensation_db.abs() < 0.05 {
        "响度匹配 0.0 分贝".to_string()
    } else if compensation_db > 0.0 {
        format!("响度匹配 +{compensation_db:.1} 分贝")
    } else {
        format!("响度匹配 {compensation_db:.1} 分贝")
    }
}

#[must_use]
pub fn format_bpm_sync_badge(sync_enabled: bool, source_bpm: Option<f32>, host_bpm: f32) -> String {
    let host = if host_bpm.is_finite() && host_bpm > 0.0 {
        host_bpm
    } else {
        120.0
    };
    match (sync_enabled, source_bpm) {
        (true, Some(src)) if src.is_finite() && src > 0.0 => {
            format!("速度同步 {src:.0}→{host:.0} 拍/分")
        }
        (true, _) => format!("速度同步 {host:.0} 拍/分"),
        (false, Some(src)) if src.is_finite() && src > 0.0 => format!("原速 {src:.0} 拍/分"),
        (false, _) => "原速试听".to_string(),
    }
}

#[must_use]
pub fn format_key_sync_badge(
    sync_enabled: bool,
    source_key: Option<&str>,
    host_key: &str,
) -> String {
    match (sync_enabled, source_key) {
        (true, Some(src)) if !src.trim().is_empty() => format!("调性锁止 {src}→{host_key}"),
        (true, _) => format!("调性锁止 {host_key}"),
        (false, Some(src)) if !src.trim().is_empty() => format!("原调 {src}"),
        (false, _) => "原调试听".to_string(),
    }
}

#[must_use]
pub fn format_loop_range_readout(start_norm: f32, end_norm: f32, transient_count: usize) -> String {
    let s_pct = (start_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    let e_pct = (end_norm.clamp(0.0, 1.0) * 100.0).round() as u32;
    format!("循环区间 {s_pct}%–{e_pct}% · 瞬态切片 {transient_count} 处")
}

#[must_use]
pub fn format_sent_notice(target_label: &str, sample_name: Option<&str>) -> String {
    let name = sample_name.unwrap_or(COPY_EMPTY_SAMPLE_NAME);
    format!("已将「{name}」{target_label}")
}
