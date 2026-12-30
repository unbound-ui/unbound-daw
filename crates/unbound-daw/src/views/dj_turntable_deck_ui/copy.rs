pub const COPY_ACC_ROOT: &str = "双四转盘黑胶唱盘与相位对齐画布工作台";
pub const COPY_ACC_CANVAS: &str =
    "顶部主时钟相位对齐仪、三频段滚动波形与节拍网格、整曲概览条及旋转黑胶唱盘画布";
pub const COPY_VIEW_TITLE: &str = "黑胶转盘与相位对齐画布";
pub const COPY_VIEW_SUBTITLE: &str = "三频段滚动波形 · 节拍网格 · 旋转黑胶唱盘 · 相位对齐仪";

pub const COPY_PHASE_METER_TITLE: &str = "相位对齐仪";
pub const COPY_PHASE_LOCK_LABEL: &str = "相位锁定";
pub const COPY_PHASE_EARLY_SCALE: &str = "-0.5 拍";
pub const COPY_PHASE_LATE_SCALE: &str = "+0.5 拍";
pub const COPY_MASTER_CLOCK_TITLE: &str = "主时钟";
pub const COPY_MASTER_BADGE: &str = "主盘";

pub const COPY_MODE_TWO_DECK: &str = "双唱盘";
pub const COPY_MODE_FOUR_DECK: &str = "四唱盘";

pub const COPY_DECK_PREFIX: &str = "唱盘";
pub const COPY_PLAYING_BADGE: &str = "播放中";
pub const COPY_PAUSED_BADGE: &str = "已暂停";

pub const COPY_CAPSULE_SYNC: &str = "同步";
pub const COPY_CAPSULE_KEY_LOCK: &str = "锁调";
pub const COPY_CAPSULE_QUANTIZE: &str = "量化";
pub const COPY_CAPSULE_SLIP: &str = "滑移";

pub const COPY_PITCH_LABEL: &str = "变速推子";
pub const COPY_CAMELOT_LABEL: &str = "调性";
pub const COPY_LOOP_ACTIVE: &str = "循环开启";
pub const COPY_LOOP_OFF: &str = "循环关闭";
pub const COPY_OVERVIEW_LABEL: &str = "整曲概览";
pub const COPY_ELAPSED_PREFIX: &str = "已播";
pub const COPY_REMAINING_PREFIX: &str = "剩余";
pub const COPY_SLIP_GHOST_HINT: &str = "滑移虚影";

pub const COPY_STATUS_READY: &str =
    "转盘演出画布就绪 · 支持双唱盘与四唱盘一键切换、同步锁调与热触发点跳转";
pub const COPY_STATUS_MODE_TWO: &str = "已切换为双唱盘宽幅视图 · 高密度波形与大尺寸黑胶盘面";
pub const COPY_STATUS_MODE_FOUR: &str = "已切换为四唱盘四路视图 · 全景监看四路相位对齐与波形";
pub const COPY_STATUS_SYNC_TOGGLED: &str = "已切换唱盘节拍同步状态 · 相位对齐仪实时跟踪主时钟";
pub const COPY_STATUS_KEY_LOCK_TOGGLED: &str = "已切换变速不变调锁定 · 移调与调性徽标已保持稳定";
pub const COPY_STATUS_QUANTIZE_TOGGLED: &str = "已切换节拍量化吸附 · 触发与循环起止自动对齐网格";
pub const COPY_STATUS_SLIP_TOGGLED: &str = "已切换滑移后台走带模式 · 黑胶盘面显示后台虚影指针";
pub const COPY_STATUS_MASTER_CHANGED: &str = "已指定新的主时钟唱盘 · 其余唱盘以新主盘相位为基准";
pub const COPY_STATUS_HOT_CUE_JUMPED: &str = "已跳转至选定热触发点 · 波形视窗与唱盘角度同步定位";
pub const COPY_STATUS_PLAY_TOGGLED: &str = "已切换唱盘走带播放状态 · 黑胶转盘转速平稳响应";
pub const COPY_STATUS_PITCH_ADJUSTED: &str = "已微调唱盘变速推子 · 有效速度与相位误差同步刷新";

pub const COPY_DEFAULT_TRACK_TITLES: [&str; 4] = [
    "午夜霓虹脉冲",
    "深海律动折射",
    "极光合成节拍",
    "黎明回声序曲",
];

pub const COPY_DEFAULT_HOT_CUE_LABELS: [&str; 8] = [
    "前奏入点",
    "鼓组切入",
    "主歌段落",
    "蓄力爬升",
    "副歌爆发",
    "人声清唱",
    "桥段过渡",
    "尾声淡出",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_PHASE_METER_TITLE,
    COPY_PHASE_LOCK_LABEL,
    COPY_PHASE_EARLY_SCALE,
    COPY_PHASE_LATE_SCALE,
    COPY_MASTER_CLOCK_TITLE,
    COPY_MASTER_BADGE,
    COPY_MODE_TWO_DECK,
    COPY_MODE_FOUR_DECK,
    COPY_DECK_PREFIX,
    COPY_PLAYING_BADGE,
    COPY_PAUSED_BADGE,
    COPY_CAPSULE_SYNC,
    COPY_CAPSULE_KEY_LOCK,
    COPY_CAPSULE_QUANTIZE,
    COPY_CAPSULE_SLIP,
    COPY_PITCH_LABEL,
    COPY_CAMELOT_LABEL,
    COPY_LOOP_ACTIVE,
    COPY_LOOP_OFF,
    COPY_OVERVIEW_LABEL,
    COPY_ELAPSED_PREFIX,
    COPY_REMAINING_PREFIX,
    COPY_SLIP_GHOST_HINT,
    COPY_STATUS_READY,
    COPY_STATUS_MODE_TWO,
    COPY_STATUS_MODE_FOUR,
    COPY_STATUS_SYNC_TOGGLED,
    COPY_STATUS_KEY_LOCK_TOGGLED,
    COPY_STATUS_QUANTIZE_TOGGLED,
    COPY_STATUS_SLIP_TOGGLED,
    COPY_STATUS_MASTER_CHANGED,
    COPY_STATUS_HOT_CUE_JUMPED,
    COPY_STATUS_PLAY_TOGGLED,
    COPY_STATUS_PITCH_ADJUSTED,
];

#[must_use]
pub fn format_bpm_readout(bpm_milli: u32) -> String {
    let clamped = bpm_milli.clamp(20_000, 300_000);
    let whole = clamped / 1000;
    let frac = (clamped % 1000) / 10;
    format!("{whole}.{frac:02} BPM")
}

#[must_use]
pub fn format_master_deck_label_zh(deck_letter: char) -> String {
    format!("{COPY_MASTER_BADGE} {deck_letter}")
}

#[must_use]
pub fn format_deck_title_zh(deck_letter: char) -> String {
    format!("{COPY_DECK_PREFIX} {deck_letter}")
}

#[must_use]
pub fn format_pitch_percent(pitch_percent: f32) -> String {
    let clamped = pitch_percent.clamp(-50.0, 50.0);
    if clamped >= 0.0 {
        format!("+{clamped:.2}%")
    } else {
        format!("{clamped:.2}%")
    }
}

#[must_use]
pub fn format_phase_offset_zh(phase_error_beats: f32) -> String {
    let clamped = phase_error_beats.clamp(-0.5, 0.5);
    if clamped.abs() < 0.005 {
        "0.00 拍".to_string()
    } else if clamped > 0.0 {
        format!("+{clamped:.2} 拍")
    } else {
        format!("{clamped:.2} 拍")
    }
}

#[must_use]
pub fn format_time_mmss_tenths(seconds: f32, negative: bool) -> String {
    let safe = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    };
    let total_tenths = (safe * 10.0).round() as u32;
    let tenths = total_tenths % 10;
    let total_secs = total_tenths / 10;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    if negative {
        format!("-{mins:02}:{secs:02}.{tenths}")
    } else {
        format!("{mins:02}:{secs:02}.{tenths}")
    }
}

#[must_use]
pub fn format_loop_beats_zh(beats: f32, active: bool) -> String {
    let beat_text = if (beats - 0.5).abs() < 0.01 {
        "1/2".to_string()
    } else if (beats - 0.25).abs() < 0.01 {
        "1/4".to_string()
    } else {
        format!("{}", beats.round().max(1.0) as u32)
    };
    if active {
        format!("循环 {beat_text} 拍")
    } else {
        format!("待循环 {beat_text} 拍")
    }
}

#[must_use]
pub fn format_hot_cue_badge(index: u8) -> String {
    format!("Cue {}", index.saturating_add(1))
}

#[must_use]
pub fn format_bar_number_zh(bar: u32) -> String {
    format!("第{bar}小节")
}
